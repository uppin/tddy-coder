//! The crate-private parts of a session's token-file renewal: the guard, the exit hook, the start
//! sequence and the restart resume. Real `SessionTokens`, real temp directories, paused time.
#![cfg(test)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_daemon_auth::{DaemonSigningKey, SessionTokens, StandaloneKeyDirectory};
use tddy_fs::DiskFs;
use tddy_github::{GitHubUser, AGENT_TOKEN_TTL};
use tddy_task::{TaskFilter, TaskRegistry, TaskState};

use super::{
    begin_session_token_renewal, run_agent_token_renewal_step, session_token_file_path,
    SessionTokenRenewal, TokenRenewalSite, TokenRenewalStepOutcome, RENEWAL_MARGIN,
    RENEWAL_TASK_KIND,
};

const SESSION_ID: &str = "01a2783d-local-worker";

fn an_operator() -> GitHubUser {
    GitHubUser {
        id: 7,
        login: "mantas".to_string(),
        avatar_url: String::new(),
        name: "Mantas".to_string(),
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

fn a_daemons_tokens() -> (SessionTokens, tempfile::TempDir) {
    let home = tempfile::tempdir().expect("daemon key dir");
    let key = DaemonSigningKey::load_or_generate(&home.path().join("signing.key"))
        .expect("daemon signing key");
    (
        SessionTokens::new(&key, Arc::new(StandaloneKeyDirectory)),
        home,
    )
}

fn a_site(tokens: &SessionTokens) -> TokenRenewalSite {
    TokenRenewalSite {
        registry: TaskRegistry::new(),
        fs: Arc::new(DiskFs),
        tokens: Some(tokens.clone()),
    }
}

async fn renewal_tasks_of(site: &TokenRenewalSite, states: Vec<TaskState>) -> usize {
    site.registry
        .list_matching(&TaskFilter {
            kind_prefix: Some(RENEWAL_TASK_KIND.to_string()),
            session_id: Some(SESSION_ID.to_string()),
            states,
            ..TaskFilter::default()
        })
        .await
        .len()
}

/// Waits (by the task's own status channel, not by polling) until the session's renewal task ended.
async fn the_renewal_ends(site: &TokenRenewalSite) -> TaskState {
    let tasks = site
        .registry
        .list_matching(&TaskFilter {
            kind_prefix: Some(RENEWAL_TASK_KIND.to_string()),
            session_id: Some(SESSION_ID.to_string()),
            ..TaskFilter::default()
        })
        .await;
    let task = tasks.first().expect("a renewal task exists");
    let mut status = task.status_watch();
    let ended = status
        .wait_for(|status| status.is_terminal())
        .await
        .expect("the status channel stays open")
        .clone();
    match ended {
        tddy_task::TaskStatus::Cancelled => TaskState::Cancelled,
        other => panic!("expected a cancelled renewal, got {other:?}"),
    }
}

#[test]
fn a_token_with_more_than_the_margin_left_is_not_renewed_and_its_file_is_untouched() {
    // Given a freshly minted token on disk
    let (daemon, _home) = a_daemons_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    std::fs::write(&token_file, &token).expect("seed token file");

    // When a renewal step runs
    let outcome = run_agent_token_renewal_step(
        &DiskFs,
        &daemon,
        SESSION_ID,
        &token_file,
        &token,
        now_unix(),
        RENEWAL_MARGIN,
    )
    .expect("the step runs");

    // Then nothing is due and the file still holds the token
    assert_eq!(
        (outcome, std::fs::read_to_string(&token_file).expect("read")),
        (TokenRenewalStepOutcome::NotDue, token)
    );
}

#[test]
fn a_token_minted_for_another_session_is_refused() {
    // Given a near-expiry token minted for another session
    let (daemon, _home) = a_daemons_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let token =
        daemon
            .signer()
            .mint_agent(&an_operator(), Duration::from_secs(600), "another-session");
    std::fs::write(&token_file, &token).expect("seed token file");

    // When a renewal step runs for this session
    let outcome = run_agent_token_renewal_step(
        &DiskFs,
        &daemon,
        SESSION_ID,
        &token_file,
        &token,
        now_unix(),
        RENEWAL_MARGIN,
    )
    .expect("the step runs");

    // Then it is refused and the file is untouched
    assert!(matches!(outcome, TokenRenewalStepOutcome::Refused(_)));
    assert_eq!(std::fs::read_to_string(&token_file).expect("read"), token);
}

#[tokio::test(start_paused = true)]
async fn a_renewal_dropped_before_its_agent_launched_is_cancelled() {
    // Given a begun renewal whose launch then fails
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let session_dir = tempfile::tempdir().expect("session dir");
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    let renewal =
        begin_session_token_renewal(&site, SESSION_ID, session_dir.path(), Some(token.as_str()))
            .await
            .expect("begins");

    // When the guard is dropped without `keep_running`
    drop(renewal);

    // Then the renewal task ends cancelled
    assert_eq!(the_renewal_ends(&site).await, TaskState::Cancelled);
}

#[tokio::test(start_paused = true)]
async fn a_renewal_kept_after_its_agent_launched_keeps_running() {
    // Given a begun renewal
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let session_dir = tempfile::tempdir().expect("session dir");
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    let renewal =
        begin_session_token_renewal(&site, SESSION_ID, session_dir.path(), Some(token.as_str()))
            .await
            .expect("begins");

    // When the launch succeeds and the guard goes away
    SessionTokenRenewal::keep_running(renewal);
    tokio::time::advance(Duration::from_secs(3600)).await;
    tokio::task::yield_now().await;

    // Then the task is still running
    assert_eq!(renewal_tasks_of(&site, vec![TaskState::Running]).await, 1);
}

#[tokio::test(start_paused = true)]
async fn the_exit_hook_cancels_the_renewal_and_still_runs_the_wrapped_hook() {
    // Given a kept renewal and an agent exit hook of its own
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let session_dir = tempfile::tempdir().expect("session dir");
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    let renewal =
        begin_session_token_renewal(&site, SESSION_ID, session_dir.path(), Some(token.as_str()))
            .await
            .expect("begins");
    let ran = Arc::new(Mutex::new(false));
    let ran_by_hook = Arc::clone(&ran);
    let own: tddy_cli_sessions::cli_session_manager::ExitHook = Box::new(move |_| {
        Box::pin(async move {
            *ran_by_hook.lock().unwrap() = true;
        })
    });
    let hook = SessionTokenRenewal::cancelling_on_exit(Some(own), &renewal, false).expect("a hook");
    SessionTokenRenewal::keep_running(renewal);

    // When the agent exits
    hook(Arc::new(Mutex::new(tddy_task::TerminalCapture::new()))).await;

    // Then the renewal ended and the wrapped hook ran
    assert_eq!(the_renewal_ends(&site).await, TaskState::Cancelled);
    assert!(*ran.lock().unwrap());
}

#[test]
fn without_a_renewal_the_exit_hook_is_returned_unchanged() {
    // Given an exit hook and no renewal
    let own: tddy_cli_sessions::cli_session_manager::ExitHook =
        Box::new(|_| Box::pin(async move {}));

    // When the hook is wrapped
    let hook = SessionTokenRenewal::cancelling_on_exit(Some(own), &None, false);
    let none = SessionTokenRenewal::cancelling_on_exit(None, &None, true);

    // Then the hook is still there, and nothing is invented for an agent without one
    assert_eq!((hook.is_some(), none.is_none()), (true, true));
}

#[tokio::test(start_paused = true)]
async fn beginning_again_waits_for_the_earlier_renewal_to_end() {
    // Given a session whose first renewal is kept running
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let session_dir = tempfile::tempdir().expect("session dir");
    let mint = || {
        daemon
            .signer()
            .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID)
    };
    let first =
        begin_session_token_renewal(&site, SESSION_ID, session_dir.path(), Some(mint().as_str()))
            .await
            .expect("begins");
    SessionTokenRenewal::keep_running(first);

    // When the session begins again, as a resume does
    let second =
        begin_session_token_renewal(&site, SESSION_ID, session_dir.path(), Some(mint().as_str()))
            .await
            .expect("begins again");
    SessionTokenRenewal::keep_running(second);

    // Then the first task had ended before the second began: one task runs, one ended
    assert_eq!(
        (
            renewal_tasks_of(&site, vec![TaskState::Running]).await,
            renewal_tasks_of(&site, vec![TaskState::Cancelled]).await
        ),
        (1, 1)
    );
}

#[tokio::test(start_paused = true)]
async fn a_restart_resumes_renewal_only_from_a_present_token_file() {
    // Given a session directory with no token file, then a blank one, then a real one
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());

    // When renewal is resumed for each
    site.resume(SESSION_ID, session_dir.path()).await;
    let with_no_file = renewal_tasks_of(&site, vec![TaskState::Running]).await;
    std::fs::write(&token_file, "  \n").expect("blank token file");
    site.resume(SESSION_ID, session_dir.path()).await;
    let with_a_blank_file = renewal_tasks_of(&site, vec![TaskState::Running]).await;
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    std::fs::write(&token_file, &token).expect("token file");
    site.resume(SESSION_ID, session_dir.path()).await;
    let with_a_token = renewal_tasks_of(&site, vec![TaskState::Running]).await;

    // Then only the present token file arms a task
    assert_eq!((with_no_file, with_a_blank_file, with_a_token), (0, 0, 1));
}
