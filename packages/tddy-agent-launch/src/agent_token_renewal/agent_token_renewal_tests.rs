//! The crate-private parts of a session's token-file renewal: the guard, the exit hook, the start
//! sequence and the restart resume. Real `SessionTokens`, real temp directories, paused time.
#![cfg(test)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_daemon_auth::{DaemonSigningKey, SessionTokens, StandaloneKeyDirectory};
use tddy_fs_testing::DiskFs;
use tddy_github_session_token::{GitHubUser, AGENT_TOKEN_TTL};
use tddy_task_api::api::{TaskFilter, TaskState};
use tddy_task_contract::MemTasks;

use tddy_remote_shell::RemoteShell;
use tddy_remote_shell_testing::{ExecOutput, FileMode, InMemoryShell};

use super::{
    begin_session_token_renewal, run_agent_token_renewal_step, run_agent_token_renewal_step_in,
    session_token_file_path, SessionTokenRenewal, TokenRenewalSite, TokenRenewalStepOutcome,
    RENEWAL_MARGIN, RENEWAL_TASK_KIND,
};
use crate::agent_session_home::{AgentSessionHome, UserSessionHome};

const SESSION_ID: &str = "01a2783d-local-worker";

fn an_operator() -> GitHubUser {
    GitHubUser {
        id: 7,
        login: "mantas".to_string(),
        avatar_url: String::new(),
        name: "Mantas".to_string(),
    }
}

/// A session whose agent runs as this daemon's own user: its token file is in the daemon's
/// session directory, as it always was.
fn in_the_daemon_session_dir(session_dir: &tempfile::TempDir) -> AgentSessionHome {
    AgentSessionHome::Daemon(session_dir.path().to_path_buf())
}

const MANTAS_TOKEN_FILE: &str =
    "/home/mantas/.tddy/sessions/01a2783d-local-worker/agent-session-token";

/// `mantas`'s shell on this host, as the supervisor relays it: directory commands succeed.
fn mantas_shell() -> InMemoryShell {
    let shell = InMemoryShell::new("os-user:mantas");
    shell.answers_when(|request| {
        request
            .command
            .contains("mkdir")
            .then(|| ExecOutput::succeeded(""))
    });
    shell
}

/// A session whose agent runs as `mantas`, another user than this daemon's (a supervised host):
/// its token file is in mantas's own session home, reached through mantas's shell.
fn in_mantas_session_home(shell: &InMemoryShell) -> AgentSessionHome {
    AgentSessionHome::User(UserSessionHome::new(
        Arc::new(shell.clone()) as Arc<dyn RemoteShell>,
        std::path::Path::new("/home/mantas"),
        SESSION_ID,
    ))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

fn a_daemons_tokens() -> (SessionTokens, tempfile::TempDir) {
    let home = tempfile::tempdir().expect("daemon key dir");
    let key = DaemonSigningKey::load_or_generate_on(
        &tddy_fs_testing::DiskFs,
        &home.path().join("signing.key"),
    )
    .expect("daemon signing key");
    (
        SessionTokens::new(&key, Arc::new(StandaloneKeyDirectory)),
        home,
    )
}

fn a_site(tokens: &SessionTokens) -> TokenRenewalSite {
    TokenRenewalSite {
        registry: Arc::new(MemTasks::new()),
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
        tddy_task_api::api::TaskStatus::Cancelled => TaskState::Cancelled,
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
    let renewal = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_the_daemon_session_dir(&session_dir),
        Some(token.as_str()),
    )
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
    let renewal = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_the_daemon_session_dir(&session_dir),
        Some(token.as_str()),
    )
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
    let renewal = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_the_daemon_session_dir(&session_dir),
        Some(token.as_str()),
    )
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
    hook(Arc::new(Mutex::new(
        tddy_task_terminal::TerminalCapture::new(),
    )))
    .await;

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
    let first = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_the_daemon_session_dir(&session_dir),
        Some(mint().as_str()),
    )
    .await
    .expect("begins");
    SessionTokenRenewal::keep_running(first);

    // When the session begins again, as a resume does
    let second = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_the_daemon_session_dir(&session_dir),
        Some(mint().as_str()),
    )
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
    site.resume(SESSION_ID, &in_the_daemon_session_dir(&session_dir))
        .await;
    let with_no_file = renewal_tasks_of(&site, vec![TaskState::Running]).await;
    std::fs::write(&token_file, "  \n").expect("blank token file");
    site.resume(SESSION_ID, &in_the_daemon_session_dir(&session_dir))
        .await;
    let with_a_blank_file = renewal_tasks_of(&site, vec![TaskState::Running]).await;
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    std::fs::write(&token_file, &token).expect("token file");
    site.resume(SESSION_ID, &in_the_daemon_session_dir(&session_dir))
        .await;
    let with_a_token = renewal_tasks_of(&site, vec![TaskState::Running]).await;

    // Then only the present token file arms a task
    assert_eq!((with_no_file, with_a_blank_file, with_a_token), (0, 0, 1));
}

#[tokio::test(start_paused = true)]
async fn a_supervised_users_token_file_is_written_in_their_own_session_home_as_that_user() {
    // Given a session whose agent runs as mantas, and the token its launch exports
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let shell = mantas_shell();
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);

    // When the session's token renewal begins
    let renewal = begin_session_token_renewal(
        &site,
        SESSION_ID,
        &in_mantas_session_home(&shell),
        Some(token.as_str()),
    )
    .await
    .map_err(|status| status.message)
    .expect("the renewal begins");
    let mut env = Vec::new();
    SessionTokenRenewal::export(&renewal, &mut env);
    SessionTokenRenewal::keep_running(renewal);

    // Then mantas's shell wrote the token owner-only in mantas's own session home, and the agent is
    // told that file — not one in the daemon's data directory it may not read
    assert_eq!(
        (
            shell.file(MANTAS_TOKEN_FILE),
            shell.file_mode(MANTAS_TOKEN_FILE),
            env,
        ),
        (
            Some(token.clone().into_bytes()),
            Some(FileMode::OwnerOnly),
            vec![(
                "TDDY_REMOTE_SESSION_TOKEN_FILE".to_string(),
                MANTAS_TOKEN_FILE.to_string()
            )],
        )
    );
}

#[tokio::test]
async fn a_due_token_in_a_users_session_home_is_renewed_there_as_that_user() {
    // Given mantas's session home holding a token with less than the margin left
    let (daemon, _home) = a_daemons_tokens();
    let shell = mantas_shell();
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), Duration::from_secs(3600), SESSION_ID);
    shell.has_file(
        MANTAS_TOKEN_FILE,
        token.clone().into_bytes(),
        FileMode::OwnerOnly,
    );

    // When the renewal check runs
    let outcome = run_agent_token_renewal_step_in(
        &DiskFs,
        &in_mantas_session_home(&shell),
        &daemon,
        SESSION_ID,
        &token,
        now_unix(),
        RENEWAL_MARGIN,
    )
    .await
    .map_err(|status| status.message);

    // Then the renewed token replaced the file through mantas's shell, still owner-only
    let renewed = match outcome {
        Ok(TokenRenewalStepOutcome::Renewed { token, .. }) => token,
        other => panic!("expected a renewal, got {other:?}"),
    };
    assert_eq!(
        (
            shell.file(MANTAS_TOKEN_FILE),
            shell.file_mode(MANTAS_TOKEN_FILE),
            renewed == token,
        ),
        (
            Some(renewed.clone().into_bytes()),
            Some(FileMode::OwnerOnly),
            false,
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_restart_resumes_renewal_from_the_token_file_in_a_users_session_home() {
    // Given mantas's session home holding the token a previous daemon renewed
    let (daemon, _home) = a_daemons_tokens();
    let site = a_site(&daemon);
    let shell = mantas_shell();
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);
    shell.has_file(MANTAS_TOKEN_FILE, token.into_bytes(), FileMode::OwnerOnly);

    // When the restarted daemon resumes the session's renewal
    site.resume(SESSION_ID, &in_mantas_session_home(&shell))
        .await;

    // Then the file was read through mantas's shell and its renewal runs
    assert_eq!(
        (
            renewal_tasks_of(&site, vec![TaskState::Running]).await,
            shell
                .calls()
                .iter()
                .any(|call| matches!(call, tddy_remote_shell_testing::ShellCall::ReadFile(path) if path == MANTAS_TOKEN_FILE)),
        ),
        (1, true)
    );
}
