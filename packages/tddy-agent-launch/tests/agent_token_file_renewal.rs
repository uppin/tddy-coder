//! Acceptance: the daemon writes each active local session's agent token to an owner-only file
//! (`<session_dir>/agent-session-token`, mode `0600`), renews it periodically before the 6 h
//! margin through `SessionTokens::renew_agent`, refuses to revive an already-expired token, and
//! stops renewing as soon as the session's cancellation token fires (`#orch-git-ssh 2/2`).

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tddy_agent_launch::agent_token_renewal::{
    cancel_session_token_file_renewal, run_agent_token_renewal_step, session_token_file_path,
    spawn_session_token_file_renewal, write_session_token_file, TokenRenewalStepOutcome,
    RENEWAL_TASK_KIND, SESSION_TOKEN_FILE_MODE,
};
use tddy_daemon_auth::{DaemonSigningKey, SessionTokens, StandaloneKeyDirectory};
use tddy_fs_testing::DiskFs;
use tddy_github_session_token::{
    GitHubUser, SessionTokenVerifier, TokenPrincipal, AGENT_TOKEN_TTL,
};
use tddy_task_api::api::{TaskBody, TaskContext, TaskSpec, TaskStatus, Tasks};
use tddy_task_contract::MemTasks;
use tokio_util::sync::CancellationToken;

const SESSION_ID: &str = "01a2783d-local-worker";
const SIX_HOURS: Duration = Duration::from_secs(6 * 3600);

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

fn an_operator() -> GitHubUser {
    GitHubUser {
        id: 7,
        login: "mantas".to_string(),
        avatar_url: String::new(),
        name: "Mantas".to_string(),
    }
}

fn a_daemon_tokens() -> (SessionTokens, tempfile::TempDir) {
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

fn file_mode(path: &std::path::Path) -> u32 {
    std::fs::metadata(path)
        .expect("token file metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn write_session_token_file_writes_an_owner_only_file_in_the_session_directory() {
    // Given a daemon's minted agent token and a session directory
    let (daemon, _home) = a_daemon_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token = daemon
        .signer()
        .mint_agent(&an_operator(), AGENT_TOKEN_TTL, SESSION_ID);

    // When the token file is written
    let written_path = write_session_token_file(&DiskFs, session_dir.path(), &token)
        .expect("token file writes cleanly");

    // Then it lives at <session_dir>/agent-session-token with mode 0600 and holds the token
    assert_eq!(written_path, session_token_file_path(session_dir.path()));
    assert_eq!(
        std::fs::read_to_string(&written_path)
            .expect("read written token")
            .trim(),
        token
    );
    assert_eq!(file_mode(&written_path), SESSION_TOKEN_FILE_MODE);
}

#[test]
fn daemon_renewal_rewrites_the_owner_only_token_file_before_the_six_hour_margin() {
    // Given an active session whose token on disk has only ten minutes left
    let (daemon, _home) = a_daemon_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let near_expiry =
        daemon
            .signer()
            .mint_agent(&an_operator(), Duration::from_secs(600), SESSION_ID);
    let old_expiry =
        SessionTokenVerifier::unverified_expiry(&near_expiry).expect("expiry in minted token");
    std::fs::write(&token_file, &near_expiry).expect("seed token file");

    // When one renewal step runs with the six-hour margin
    let outcome = run_agent_token_renewal_step(
        &DiskFs,
        &daemon,
        SESSION_ID,
        &token_file,
        &near_expiry,
        now_unix(),
        SIX_HOURS,
    )
    .expect("renewal step succeeds");

    // Then the daemon renewed the token, rewrote the file owner-only, and extended its expiry
    let TokenRenewalStepOutcome::Renewed {
        token: renewed_token,
        expires_at_unix,
    } = outcome
    else {
        panic!("expected TokenRenewalStepOutcome::Renewed, got {outcome:?}");
    };
    assert!(
        expires_at_unix > old_expiry + 86_400 - 1_200,
        "renewed expiry {expires_at_unix} should extend about a full 24 h TTL past {old_expiry}"
    );
    let claims = daemon
        .verifier()
        .verify_now(&renewed_token)
        .expect("renewed token verifies under this daemon's key");
    assert_eq!(
        (
            claims.login.as_str(),
            claims.principal,
            claims.session_id.as_deref()
        ),
        ("mantas", Some(TokenPrincipal::Agent), Some(SESSION_ID))
    );
    assert_eq!(
        std::fs::read_to_string(&token_file)
            .expect("read rewritten token")
            .trim(),
        renewed_token
    );
    assert_eq!(file_mode(&token_file), SESSION_TOKEN_FILE_MODE);
}

#[test]
fn daemon_renewal_never_revives_an_already_expired_token() {
    // Given an agent token issued 25 hours ago (already expired past 24 h TTL) on disk
    let (daemon, _home) = a_daemon_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let expired = daemon.signer().mint_agent_with_issued_at(
        &an_operator(),
        SystemTime::now() - Duration::from_secs(25 * 3600),
        AGENT_TOKEN_TTL,
        SESSION_ID,
    );
    std::fs::write(&token_file, &expired).expect("seed expired token");

    // When a renewal step runs
    let outcome = run_agent_token_renewal_step(
        &DiskFs,
        &daemon,
        SESSION_ID,
        &token_file,
        &expired,
        now_unix(),
        SIX_HOURS,
    )
    .expect("step reports refusal as an outcome");

    // Then renewal is refused and the file on disk is left untouched
    assert!(
        matches!(outcome, TokenRenewalStepOutcome::Refused(_)),
        "expected TokenRenewalStepOutcome::Refused for expired token, got {outcome:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&token_file)
            .expect("read untouched token")
            .trim(),
        expired
    );
}

#[tokio::test(start_paused = true)]
async fn cancelling_a_sessions_renewal_task_stops_future_rewrites() {
    // Given a running background renewal task for a session with a near-expiry token
    let (daemon, _home) = a_daemon_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let near_expiry =
        daemon
            .signer()
            .mint_agent(&an_operator(), Duration::from_secs(600), SESSION_ID);
    std::fs::write(&token_file, &near_expiry).expect("seed initial token");
    let cancel = CancellationToken::new();
    let check_interval = Duration::from_millis(10);

    // When the background renewal loop runs its first check
    let handle = spawn_session_token_file_renewal(
        Arc::new(DiskFs),
        daemon.clone(),
        SESSION_ID.to_string(),
        token_file.clone(),
        near_expiry.clone(),
        check_interval,
        SIX_HOURS,
        cancel.clone(),
    );
    tokio::time::advance(check_interval).await;
    tokio::task::yield_now().await;

    // Then the loop rewrote the token file with a valid renewed token
    let renewed_on_disk = std::fs::read_to_string(&token_file)
        .expect("read token file")
        .trim()
        .to_string();
    assert_ne!(renewed_on_disk, near_expiry, "the loop must have renewed");
    daemon
        .verifier()
        .verify_now(&renewed_on_disk)
        .expect("renewed token on disk verifies");

    // And cancelling the session stops the background task, which rewrites nothing afterwards,
    // even over several check intervals before the task is awaited
    cancel.cancel();
    std::fs::write(&token_file, &near_expiry).expect("put a near-expiry token back");
    tokio::time::advance(check_interval * 5).await;
    tokio::task::yield_now().await;
    assert_eq!(
        std::fs::read_to_string(&token_file)
            .expect("read token file")
            .trim(),
        near_expiry,
        "a cancelled renewal must not rewrite the file"
    );
    tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("renewal task exits promptly after cancellation")
        .expect("renewal task exits without panicking");
}

#[tokio::test(start_paused = true)]
async fn a_renewal_task_ends_by_itself_once_its_token_file_is_gone() {
    // Given a running renewal task for a session whose directory (and token file) was deleted
    let (daemon, _home) = a_daemon_tokens();
    let session_dir = tempfile::tempdir().expect("session dir");
    let token_file = session_token_file_path(session_dir.path());
    let near_expiry =
        daemon
            .signer()
            .mint_agent(&an_operator(), Duration::from_secs(600), SESSION_ID);
    std::fs::write(&token_file, &near_expiry).expect("seed token file");
    std::fs::remove_file(&token_file).expect("delete the session's token file");
    let never_cancelled = CancellationToken::new();

    // When the loop checks
    let handle = spawn_session_token_file_renewal(
        Arc::new(DiskFs),
        daemon.clone(),
        SESSION_ID.to_string(),
        token_file.clone(),
        near_expiry,
        Duration::from_millis(10),
        SIX_HOURS,
        never_cancelled.clone(),
    );

    // Then it ends without being cancelled and never recreates the file
    tokio::time::timeout(Duration::from_secs(2), handle)
        .await
        .expect("the renewal task ends once its token file is gone")
        .expect("renewal task exits without panicking");
    assert!(!never_cancelled.is_cancelled());
    assert!(!token_file.exists(), "the loop must not recreate the file");
}

struct UntilCancelled;

#[async_trait::async_trait]
impl TaskBody for UntilCancelled {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        ctx.cancel_token().cancelled().await;
        TaskStatus::Cancelled
    }
}

/// The spec of `session_id`'s renewal task.
fn a_renewal_of(session_id: &str) -> TaskSpec {
    TaskSpec {
        kind: RENEWAL_TASK_KIND.to_string(),
        session_id: session_id.to_string(),
        ..TaskSpec::default()
    }
}

#[tokio::test]
async fn cancelling_a_sessions_renewal_cancels_only_that_sessions_renewal_tasks() {
    // Given renewal tasks of two sessions in one registry
    let registry = MemTasks::new();
    let stopped = registry
        .spawn_with(Box::new(UntilCancelled), a_renewal_of("session-stopped"))
        .await;
    let other = registry
        .spawn_with(Box::new(UntilCancelled), a_renewal_of("session-other"))
        .await;

    // When the first session's renewal is cancelled
    cancel_session_token_file_renewal(&registry, "session-stopped").await;

    // Then only its task was cancelled
    assert!(stopped.cancel.is_cancelled());
    assert!(!other.cancel.is_cancelled());
}
