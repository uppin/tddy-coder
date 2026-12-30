//! Unit tests: one `acting_identity` resolution at the session edge, as the `GIT_*` pairs a
//! co-located claude-cli session is launched with.
//!
//! Changeset: docs/dev/1-WIP/2026-09-19-keyring-github-identity.md (M2)

use super::session_acting_identity::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use tddy_accounts::{
    AccountsError, IdentityError, LinkedIdentity, META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB,
};
use tddy_credentials::{
    AccountId, CredentialRecord, CredentialStore, ProviderId, SecretString, SessionVaults,
    FIRST_VERSION,
};
use tddy_projects::project_storage::AccountAssignment;
use tddy_testing_commons::process_env::ProcessEnv;

const ADA: &str = "ada";
const ADAS_SESSION: &str = "session-token-for-ada";
const ADAS_PASSPHRASE: &str = "correct horse battery staple";

fn github() -> ProviderId {
    ProviderId::new(PROVIDER_GITHUB)
}

fn a_github_account(account: &str, login: &str, subject_id: &str) -> CredentialRecord {
    CredentialRecord {
        provider: github(),
        account: AccountId::new(account),
        label: format!("{login}'s account"),
        secret: SecretString::new(format!("ghp_{login}_token")),
        metadata: BTreeMap::from([
            (META_SUBJECT_ID.to_string(), subject_id.to_string()),
            (META_SUBJECT.to_string(), login.to_string()),
        ]),
        updated_at: 1_700_000_000,
        version: FIRST_VERSION,
    }
}

fn assigned(account: &str) -> Vec<AccountAssignment> {
    vec![AccountAssignment {
        provider: PROVIDER_GITHUB.to_string(),
        account_id: account.to_string(),
    }]
}

fn pair<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn ada_and_grace_held() -> Vec<CredentialRecord> {
    vec![
        a_github_account("acct-ada", "ada", "101"),
        a_github_account("acct-grace", "grace", "202"),
    ]
}

/// A daemon on which Ada has unlocked a vault holding `records`.
/// The daemon's environment carrying GitHub token variables, held (and put back afterwards) under
/// the lock every environment-changing test of this binary shares.
fn a_daemon_exporting_github_tokens() -> ProcessEnv {
    ProcessEnv::lock()
        .setting("GITHUB_TOKEN", "ghp_from_the_environment")
        .setting("GH_TOKEN", "ghp_from_the_environment")
}

fn a_daemon_where_ada_unlocked(
    records: Vec<CredentialRecord>,
) -> (tempfile::TempDir, SessionAccountAccess) {
    let (dir, vaults) = vaults_where_ada_unlocked(records);
    (dir, access_with(Some(vaults), ADAS_SESSION))
}

/// The vaults of a daemon on which Ada has unlocked hers, holding `records`.
fn vaults_where_ada_unlocked(
    records: Vec<CredentialRecord>,
) -> (tempfile::TempDir, Arc<SessionVaults>) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let passphrase = SecretString::new(ADAS_PASSPHRASE);
    let store = CredentialStore::create_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        &CredentialStore::path_in(dir.path(), ADA),
        &passphrase,
        ADA,
    )
    .expect("Ada's vault is created");
    for record in records {
        store.put(record).expect("the record is retained");
    }
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        dir.path(),
    ));
    vaults
        .unlock(ADA, &passphrase)
        .expect("Ada's passphrase opens her vault");
    (dir, vaults)
}

fn access_with(vaults: Option<Arc<SessionVaults>>, token: &str) -> SessionAccountAccess {
    SessionAccountAccess::new(
        &tddy_fs_testing::disk_fs(),
        vaults,
        Arc::new(|t: &str| (t == ADAS_SESSION).then(|| ADA.to_string())),
        token,
    )
}

#[test]
fn an_assigned_held_account_yields_exactly_its_four_git_pairs_and_the_git_ssh_wrapper() {
    // Given a project assigned to Ada's account, which this host holds
    let assignments = assignments_of(&assigned("acct-ada"));

    // When the session's environment is resolved
    let pairs = git_environment_for(&assignments, &ada_and_grace_held()).expect("ada resolves");

    // Then it is her four author and committer variables plus the git ssh routing entry, and
    // nothing else — no token, no askpass
    let mut keys: Vec<&str> = pairs.iter().map(|(k, _)| k.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "GIT_AUTHOR_EMAIL",
            "GIT_AUTHOR_NAME",
            "GIT_COMMITTER_EMAIL",
            "GIT_COMMITTER_NAME",
            "GIT_SSH_COMMAND"
        ]
    );
    assert_eq!(pair(&pairs, "GIT_AUTHOR_NAME"), Some("ada"));
    assert_eq!(
        pair(&pairs, "GIT_COMMITTER_EMAIL"),
        Some("101+ada@users.noreply.github.com")
    );
}

#[test]
fn the_token_of_the_account_is_never_among_the_pairs() {
    // Given a resolvable project
    let assignments = assignments_of(&assigned("acct-ada"));

    // When the session's environment is resolved
    let pairs = git_environment_for(&assignments, &ada_and_grace_held()).expect("ada resolves");

    // Then no value carries the token
    assert!(pairs.iter().all(|(_, v)| !v.contains("ghp_ada_token")));
}

#[test]
fn a_project_with_no_assignment_is_refused_as_not_assigned() {
    // Given a project assigning nothing
    let assignments = assignments_of(&[]);

    // When the session's environment is resolved
    let refusal = git_environment_for(&assignments, &ada_and_grace_held());

    // Then the refusal says no account is assigned
    assert_eq!(
        refusal,
        Err(IdentityError::NotAssigned { provider: github() })
    );
}

#[test]
fn an_assignment_this_host_does_not_hold_is_refused_distinctly_from_no_assignment() {
    // Given a project assigned to an account the vault lacks
    let assignments = assignments_of(&assigned("acct-nobody"));

    // When the session's environment is resolved
    let refusal = git_environment_for(&assignments, &ada_and_grace_held());

    // Then the refusal is UnknownOnThisHost, not NotAssigned
    assert!(matches!(
        refusal,
        Err(IdentityError::UnknownOnThisHost { .. })
    ));
}

#[test]
fn a_github_token_in_the_process_environment_does_not_change_the_result() {
    // Given GITHUB_TOKEN exported in the daemon's environment
    let _env = a_daemon_exporting_github_tokens();

    // When an unassigned project and an assigned one are resolved
    let unassigned = git_environment_for(&assignments_of(&[]), &ada_and_grace_held());
    let resolved = git_environment_for(
        &assignments_of(&assigned("acct-ada")),
        &ada_and_grace_held(),
    )
    .expect("ada resolves");

    // Then the environment rescued nothing and leaked into nothing
    assert!(unassigned.is_err());
    assert!(resolved
        .iter()
        .all(|(_, v)| !v.contains("from_the_environment")));
}

#[test]
fn the_vault_backed_resolution_yields_the_assigned_accounts_pairs() {
    // Given Ada's unlocked vault holding her account
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When her session's start resolves a project assigned to Grace's account
    let pairs = access
        .session_identity("s1", Some(&assigned("acct-grace")))
        .git_environment;

    // Then the commits are Grace's
    assert_eq!(pair(&pairs, "GIT_AUTHOR_NAME"), Some("grace"));
}

#[test]
fn without_vaults_the_refusal_says_so_and_the_session_gets_no_pairs() {
    // Given a start with no vaults wired
    let access = access_with(None, ADAS_SESSION);

    // When it resolves an assigned project
    let refusal = access.acting_identity(&assigned("acct-ada")).err();
    let inherited = access
        .session_identity("s1", Some(&assigned("acct-ada")))
        .git_environment;

    // Then the refusal is named, and the session still proceeds without GIT_* variables
    assert_eq!(refusal, Some(SessionIdentityRefusal::NoVaultsConfigured));
    assert!(inherited.is_empty());
}

#[test]
fn a_token_no_session_owns_is_refused_as_such_and_the_session_gets_no_pairs() {
    // Given a start carrying a token no session owns
    let dir = tempfile::tempdir().expect("a temporary directory");
    let access = access_with(
        Some(Arc::new(SessionVaults::new(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            dir.path(),
        ))),
        "stale-token",
    );

    // When it resolves an assigned project
    let refusal = access.acting_identity(&assigned("acct-ada")).err();

    // Then the refusal is NoSuchSession, distinct from a locked or missing vault
    assert_eq!(
        refusal,
        Some(SessionIdentityRefusal::Vault(AccountsError::NoSuchSession))
    );
    assert!(access
        .session_identity("s1", Some(&assigned("acct-ada")))
        .git_environment
        .is_empty());
}

#[test]
fn an_unassigned_project_in_an_open_vault_starts_without_pairs() {
    // Given Ada's unlocked vault and a project assigning no account
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When the start asks for the environment
    let refusal = access.acting_identity(&[]).err();
    let inherited = access.session_identity("s1", Some(&[])).git_environment;

    // Then the refusal is the identity's, and no variables are added
    assert_eq!(
        refusal,
        Some(SessionIdentityRefusal::Identity(
            IdentityError::NotAssigned { provider: github() }
        ))
    );
    assert!(inherited.is_empty());
}

#[test]
fn the_two_vault_refusals_read_differently() {
    // Given the refusals of a missing session and a locked vault
    let no_session = SessionIdentityRefusal::Vault(AccountsError::NoSuchSession).to_string();
    let locked = SessionIdentityRefusal::Vault(AccountsError::Locked).to_string();

    // Then their messages differ
    assert_ne!(no_session, locked);
}

/// The handler a session's listener carries, for a project assigning `accounts`, over Ada's vault —
/// bound the way a session start binds it, from the one resolution.
fn credential_handler_over(
    access: SessionAccountAccess,
    accounts: &[AccountAssignment],
) -> SharedGithubCredential {
    access
        .session_identity("s1", Some(accounts))
        .github_credential
        .expect("a project row binds a handler")
}

#[tokio::test]
async fn the_credential_handler_returns_the_token_of_the_account_the_project_assigns() {
    // Given Ada's unlocked vault holding two accounts, and a project assigned to Grace's
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());
    let handler = credential_handler_over(access, &assigned("acct-grace"));

    // When the agent asks for its GitHub token
    let token = handler.github_token().await;

    // Then it is Grace's, not Ada's
    assert_eq!(token, Ok("ghp_grace_token".to_string()));
}

#[tokio::test]
async fn the_credential_handler_refuses_an_unassigned_project_with_the_resolvers_message() {
    // Given a project that assigns no account
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());
    let handler = credential_handler_over(access, &[]);

    // When the agent asks for its GitHub token
    let token = handler.github_token().await;

    // Then the refusal is the NotAssigned message
    assert_eq!(
        token,
        Err(IdentityError::NotAssigned { provider: github() }.to_string())
    );
}

#[tokio::test]
async fn the_credential_handler_tells_an_unheld_assignment_apart_from_no_assignment() {
    // Given a project assigned to an account this host does not hold
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());
    let handler = credential_handler_over(access, &assigned("acct-nobody"));

    // When the agent asks for its GitHub token
    let token = handler.github_token().await;

    // Then the refusal is UnknownOnThisHost's message, which is not NotAssigned's
    let unknown = IdentityError::UnknownOnThisHost {
        provider: github(),
        account: AccountId::new("acct-nobody"),
    }
    .to_string();
    assert_eq!(token, Err(unknown));
    assert_ne!(
        IdentityError::NotAssigned { provider: github() }.to_string(),
        token.unwrap_err()
    );
}

#[tokio::test]
async fn a_github_token_in_the_daemons_environment_rescues_nothing_and_replaces_nothing() {
    // Given GITHUB_TOKEN exported in the daemon's environment
    let _env = a_daemon_exporting_github_tokens();
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When an unassigned and an assigned project each ask for a token
    let unassigned = credential_handler_over(access.clone(), &[])
        .github_token()
        .await;
    let assigned = credential_handler_over(access, &assigned("acct-ada"))
        .github_token()
        .await;

    // Then the first is refused and the second is the account's own
    assert!(unassigned.is_err());
    assert_eq!(assigned, Ok("ghp_ada_token".to_string()));
}

#[tokio::test]
async fn the_credential_handler_names_a_vault_it_cannot_read() {
    // Given a session start that carried no vaults
    let handler = credential_handler_over(access_with(None, ADAS_SESSION), &assigned("acct-ada"));

    // When the agent asks for its GitHub token
    let token = handler.github_token().await;

    // Then the refusal says no vault is available
    assert_eq!(
        token,
        Err(SessionIdentityRefusal::NoVaultsConfigured.to_string())
    );
}

#[tokio::test]
async fn each_call_reads_the_vault_as_it_stands() {
    // Given a session started while Ada's session token was live, and a token owner that can expire
    let (_dir, vaults) = vaults_where_ada_unlocked(ada_and_grace_held());
    let owner_signed_in = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let signed_in = Arc::clone(&owner_signed_in);
    let access = SessionAccountAccess::new(
        &tddy_fs_testing::disk_fs(),
        Some(vaults),
        Arc::new(move |t: &str| {
            (t == ADAS_SESSION && signed_in.load(std::sync::atomic::Ordering::SeqCst))
                .then(|| ADA.to_string())
        }),
        ADAS_SESSION,
    );
    let handler = credential_handler_over(access, &assigned("acct-ada"));
    let while_signed_in = handler.github_token().await;

    // When the owner's session ends and the agent asks again
    owner_signed_in.store(false, std::sync::atomic::Ordering::SeqCst);
    let once_signed_out = handler.github_token().await;

    // Then the first answer was the token and the second a refusal: nothing was kept from the first
    assert_eq!(while_signed_in, Ok("ghp_ada_token".to_string()));
    assert_eq!(
        once_signed_out,
        Err(SessionIdentityRefusal::Vault(AccountsError::NoSuchSession).to_string())
    );
}

// ── A session's identity: the commit pairs and the token handler, from one lookup ─────────

#[tokio::test]
async fn a_project_that_could_not_be_read_gives_the_session_neither_pairs_nor_a_handler() {
    // Given Ada's unlocked vault and a project row that could not be read
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When the session's identity is resolved with no assignments to resolve
    let identity = access.session_identity("s1", None);

    // Then the agent keeps the checkout's identity and its tools get no token
    assert!(identity.git_environment.is_empty());
    assert!(identity.github_credential.is_none());
}

#[tokio::test]
async fn an_assigned_project_gives_the_session_its_pairs_and_a_handler_for_the_same_account() {
    // Given Ada's unlocked vault holding two accounts, and a project assigned to Grace's
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When the session's identity is resolved
    let identity = access.session_identity("s1", Some(&assigned("acct-grace")));

    // Then the commits are Grace's, and so is the token the tools are given
    assert_eq!(
        pair(&identity.git_environment, "GIT_AUTHOR_NAME"),
        Some("grace")
    );
    let handler = identity.github_credential.expect("a handler is bound");
    assert_eq!(
        handler.github_token().await,
        Ok("ghp_grace_token".to_string())
    );
}

#[tokio::test]
async fn a_refused_assignment_still_binds_a_handler_that_refuses_with_the_reason() {
    // Given a project assigning nothing, in Ada's open vault
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When the session's identity is resolved
    let identity = access.session_identity("s1", Some(&[]));

    // Then no pairs are added, and the tools' request is refused with the resolver's message
    assert!(identity.git_environment.is_empty());
    let handler = identity.github_credential.expect("a handler is bound");
    assert_eq!(
        handler.github_token().await,
        Err(IdentityError::NotAssigned { provider: github() }.to_string())
    );
}

// ── The token for a daemon-side operation, over the project's assignments ─────────────────

fn ada_is_ada(token: &str) -> Option<String> {
    (token == ADAS_SESSION).then(|| ADA.to_string())
}

#[test]
fn a_daemon_side_operation_gets_the_token_of_the_account_the_project_assigns() {
    // Given Ada's unlocked vault holding two accounts, and a project assigned to Grace's
    let (_dir, vaults) = vaults_where_ada_unlocked(ada_and_grace_held());

    // When an operation Ada's session asks for resolves the project's token
    let token = project_github_token(
        &tddy_fs_testing::disk_fs(),
        Some(vaults),
        Arc::new(ada_is_ada),
        ADAS_SESSION,
        &assigned("acct-grace"),
    );

    // Then it is Grace's
    assert_eq!(token, Ok("ghp_grace_token".to_string()));
}

#[test]
fn a_daemon_side_operation_on_an_unassigned_project_is_refused_with_the_resolvers_message() {
    // Given Ada's unlocked vault and a project assigning no account, with GITHUB_TOKEN exported
    let _env = a_daemon_exporting_github_tokens();
    let (_dir, vaults) = vaults_where_ada_unlocked(ada_and_grace_held());

    // When an operation Ada's session asks for resolves the project's token
    let token = project_github_token(
        &tddy_fs_testing::disk_fs(),
        Some(vaults),
        Arc::new(ada_is_ada),
        ADAS_SESSION,
        &[],
    );

    // Then the refusal is NotAssigned's message, and the environment rescued nothing
    assert_eq!(
        token,
        Err(IdentityError::NotAssigned { provider: github() }.to_string())
    );
}

#[test]
fn a_daemon_side_operation_with_no_vaults_names_that() {
    // Given a daemon with no vaults wired
    // When an operation resolves the project's token
    let token = project_github_token(
        &tddy_fs_testing::disk_fs(),
        None,
        Arc::new(ada_is_ada),
        ADAS_SESSION,
        &assigned("acct-ada"),
    );

    // Then the refusal says no vault is available
    assert_eq!(
        token,
        Err(SessionIdentityRefusal::NoVaultsConfigured.to_string())
    );
}

// ── One resolution: the account is chosen at the session's start and pinned ───────────────

fn vault_of(vaults: &Arc<SessionVaults>) -> tddy_accounts::SessionVaultAccountStore {
    tddy_accounts::SessionVaultAccountStore::new(
        Arc::clone(vaults) as Arc<dyn tddy_credentials::CredentialVaults>,
        Arc::new(|t: &str| (t == ADAS_SESSION).then(|| ADA.to_string())),
    )
}

#[tokio::test]
async fn a_start_refused_because_the_vault_was_locked_keeps_refusing_after_it_is_unlocked() {
    // Given a session started while Ada's vault was locked: no pairs, the vault's refusal
    let dir = tempfile::tempdir().expect("a temporary directory");
    let passphrase = SecretString::new(ADAS_PASSPHRASE);
    let store = CredentialStore::create_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        &CredentialStore::path_in(dir.path(), ADA),
        &passphrase,
        ADA,
    )
    .expect("Ada's vault is created");
    store
        .put(a_github_account("acct-ada", "ada", "101"))
        .expect("the record is retained");
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        dir.path(),
    ));
    let identity = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION)
        .session_identity("s1", Some(&assigned("acct-ada")));
    let handler = identity.github_credential.expect("a handler is bound");
    let refusal = SessionIdentityRefusal::Vault(AccountsError::Locked).to_string();
    assert!(identity.git_environment.is_empty());

    // When Ada unlocks the vault and the agent asks for a token
    vaults
        .unlock(ADA, &passphrase)
        .expect("the passphrase opens it");
    let token = handler.github_token().await;

    // Then the session is still refused, with the start's reason: its commits are not Ada's
    assert_eq!(token, Err(refusal));
}

#[tokio::test]
async fn a_start_refused_for_an_unheld_account_keeps_refusing_once_the_account_arrives() {
    // Given a session started for a project assigned to an account the vault does not hold yet
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account("acct-ada", "ada", "101")]);
    let identity = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION)
        .session_identity("s1", Some(&assigned("acct-grace")));
    let handler = identity.github_credential.expect("a handler is bound");
    let unknown = IdentityError::UnknownOnThisHost {
        provider: github(),
        account: AccountId::new("acct-grace"),
    }
    .to_string();

    // When the account is linked afterwards and the agent asks for a token
    vaults
        .retain(ADA, a_github_account("acct-grace", "grace", "202"))
        .expect("the record is retained");
    let token = handler.github_token().await;

    // Then it is still refused with the start's reason, and no pairs were ever given
    assert_eq!(token, Err(unknown));
    assert!(identity.git_environment.is_empty());
}

#[tokio::test]
async fn a_start_refused_for_no_assignment_is_not_rescued_by_the_environment_or_a_later_assignment()
{
    // Given GITHUB_TOKEN exported, and a session started for a project assigning nothing
    let _env = a_daemon_exporting_github_tokens();
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());
    let handler = credential_handler_over(access, &[]);

    // When the agent asks, twice
    let first = handler.github_token().await;
    let second = handler.github_token().await;

    // Then both are the NotAssigned refusal, word for word
    let refusal = Err(IdentityError::NotAssigned { provider: github() }.to_string());
    assert_eq!(first, refusal);
    assert_eq!(second, refusal);
}

#[tokio::test]
async fn the_token_stays_the_started_accounts_when_a_second_account_appears() {
    // Given a session started for Ada's account
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account("acct-ada", "ada", "101")]);
    let access = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION);
    let handler = credential_handler_over(access, &assigned("acct-ada"));

    // When a second GitHub account appears in the vault
    vaults
        .retain(ADA, a_github_account("acct-grace", "grace", "202"))
        .expect("the record is retained");

    // Then the token is still Ada's
    assert_eq!(
        handler.github_token().await,
        Ok("ghp_ada_token".to_string())
    );
}

#[tokio::test]
async fn the_started_accounts_token_is_never_replaced_by_another_accounts_when_it_is_removed() {
    // Given a session started for Ada's account, with Grace's also held
    let (_dir, vaults) = vaults_where_ada_unlocked(ada_and_grace_held());
    let access = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION);
    let handler = credential_handler_over(access, &assigned("acct-ada"));

    // When Ada's record is removed from the vault
    use tddy_accounts::AccountStore;
    vault_of(&vaults)
        .remove(ADAS_SESSION, &github(), &AccountId::new("acct-ada"))
        .expect("the record is removed");
    let token = handler.github_token().await;

    // Then the answer is a refusal naming Ada's account, not Grace's token
    assert_eq!(
        token,
        Err(IdentityError::UnknownOnThisHost {
            provider: github(),
            account: AccountId::new("acct-ada"),
        }
        .to_string())
    );
}

#[tokio::test]
async fn the_commit_pairs_and_the_token_derive_from_one_record() {
    // Given a project assigned to Grace's account, in a vault holding Ada's and Grace's
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());

    // When the session's identity is resolved
    let identity = access.session_identity("s1", Some(&assigned("acct-grace")));

    // Then the author, the committer email and the token are all Grace's
    assert_eq!(
        pair(&identity.git_environment, "GIT_COMMITTER_NAME"),
        Some("grace")
    );
    assert_eq!(
        pair(&identity.git_environment, "GIT_AUTHOR_EMAIL"),
        Some("202+grace@users.noreply.github.com")
    );
    let token = identity
        .github_credential
        .expect("a handler")
        .github_token()
        .await;
    assert_eq!(token, Ok("ghp_grace_token".to_string()));
}

// ---------------------------------------------------------------------------
// Local gh: the host's own `gh` login instead of a vault account
// ---------------------------------------------------------------------------

const GITHUB_COM_URL: &str = "https://github.com/acme/alpha.git";

fn the_current_os_user() -> String {
    std::env::var("USER").expect("USER must be set to resolve the session's OS user")
}

/// Sorted `KEY=value` lines, so a whole environment compares as one value.
fn lines_of(pairs: &[(String, String)]) -> Vec<String> {
    let mut lines: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
    lines.sort_unstable();
    lines
}

/// The `gh` at `program`, run as this daemon forks it.
fn the_gh_at(program: std::path::PathBuf) -> tddy_host_service::GithubCli {
    tddy_host_service::GithubCli::at(
        program,
        Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_fs_testing::disk_fs(),
        )),
    )
}

/// Session access whose `gh` is logged in to github.com as ada (GitHub user 101).
fn access_where_gh_is_logged_in_as_ada(dir: &std::path::Path) -> SessionAccountAccess {
    let gh = tddy_testing_commons::gh_cli::a_gh_cli(dir)
        .logged_in_as("ada", 101)
        .with_token("gho_ada_from_the_hosts_gh")
        .build();
    SessionAccountAccess::none(&tddy_fs_testing::disk_fs()).with_github_cli(the_gh_at(gh))
}

/// Session access whose `gh` is logged in to nothing.
fn access_where_gh_is_logged_out(dir: &std::path::Path) -> SessionAccountAccess {
    let gh = tddy_testing_commons::gh_cli::a_gh_cli(dir).build();
    SessionAccountAccess::none(&tddy_fs_testing::disk_fs()).with_github_cli(the_gh_at(gh))
}

fn a_local_gh_project_at<'a>(os_user: &'a str, git_url: &'a str) -> Option<ProjectGithub<'a>> {
    Some(ProjectGithub::LocalGh { os_user, git_url })
}

#[test]
fn a_local_gh_project_yields_the_gh_logins_four_pairs_its_github_source_and_the_git_ssh_wrapper() {
    // Given a Local gh project on github.com, and gh logged in there as ada
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();

    // When the session's identity is resolved
    let identity =
        access.project_session_identity("s1", a_local_gh_project_at(&os_user, GITHUB_COM_URL));

    // Then it is her four pairs, the source naming the host, and the git ssh routing entry — no token
    assert_eq!(
        lines_of(&identity.git_environment),
        [
            "GIT_AUTHOR_EMAIL=101+ada@users.noreply.github.com",
            "GIT_AUTHOR_NAME=ada",
            "GIT_COMMITTER_EMAIL=101+ada@users.noreply.github.com",
            "GIT_COMMITTER_NAME=ada",
            "GIT_SSH_COMMAND=tddy-tools git-ssh",
            "TDDY_GITHUB_SOURCE=local-gh:github.com",
        ]
    );
}

#[test]
fn a_local_gh_project_whose_gh_is_logged_out_carries_its_source_and_no_pairs() {
    // Given a Local gh project on a host whose gh is logged in to nothing
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_out(dir.path());
    let os_user = the_current_os_user();

    // When the session's identity is resolved
    let identity =
        access.project_session_identity("s1", a_local_gh_project_at(&os_user, GITHUB_COM_URL));

    // Then the session starts under the checkout's identity, still told to ask gh
    assert_eq!(
        lines_of(&identity.git_environment),
        ["TDDY_GITHUB_SOURCE=local-gh:github.com"]
    );
}

#[test]
fn a_local_gh_project_whose_git_url_names_no_host_carries_neither() {
    // Given a Local gh project registered with no git URL
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();

    // When the session's identity is resolved
    let identity = access.project_session_identity("s1", a_local_gh_project_at(&os_user, ""));

    // Then there is no host to ask gh about: no pairs, no source
    assert_eq!(lines_of(&identity.git_environment), Vec::<String>::new());
}

#[tokio::test]
async fn a_local_gh_sessions_host_never_hands_out_a_token() {
    // Given a Local gh session whose gh holds a token
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();
    let identity =
        access.project_session_identity("s1", a_local_gh_project_at(&os_user, GITHUB_COM_URL));

    // When something asks the session's host for a token over its socket
    let answer = identity
        .github_credential
        .expect("a project row binds a handler")
        .github_token()
        .await;

    // Then it is refused, saying the token is gh's to give
    let refusal = answer.expect_err("a Local gh session's host hands out no token");
    assert!(refusal.contains("local gh"), "got: {refusal}");
}

#[test]
fn a_local_gh_identity_relayed_by_another_os_user_carries_only_a_logged_out_gh() {
    // Given a Local gh session's identity
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();
    let identity =
        access.project_session_identity("s1", a_local_gh_project_at(&os_user, GITHUB_COM_URL));
    let logged_out = dir.path().join("logged-out-gh");

    // When a relay running as another OS user applies it
    let relayed = identity.relayed_by(RelayUser::OtherUser, &logged_out);

    // Then that relay's gh is logged out, and no commit identity is claimed
    assert_eq!(
        relayed,
        vec![(
            "GH_CONFIG_DIR".to_string(),
            logged_out.display().to_string()
        )]
    );
}

#[test]
fn an_unreadable_git_url_local_gh_identity_relayed_by_another_os_user_carries_only_a_logged_out_gh()
{
    // Given a Local gh session whose project's git URL names no host
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();
    let identity = access.project_session_identity("s1", a_local_gh_project_at(&os_user, ""));
    let logged_out = dir.path().join("logged-out-gh");

    // When a relay running as another OS user applies it
    let relayed = identity.relayed_by(RelayUser::OtherUser, &logged_out);

    // Then that relay's gh is still logged out: the session is Local gh with or without a host
    assert_eq!(
        relayed,
        vec![(
            "GH_CONFIG_DIR".to_string(),
            logged_out.display().to_string()
        )]
    );
}

#[test]
fn a_local_gh_identity_relayed_by_the_session_user_keeps_its_identity() {
    // Given a Local gh session's identity
    let dir = tempfile::tempdir().unwrap();
    let access = access_where_gh_is_logged_in_as_ada(dir.path());
    let os_user = the_current_os_user();
    let identity =
        access.project_session_identity("s1", a_local_gh_project_at(&os_user, GITHUB_COM_URL));
    let expected = lines_of(&identity.git_environment);

    // When a relay running as the session's own user applies it
    let relayed = identity.relayed_by(RelayUser::SessionUser, &dir.path().join("logged-out-gh"));

    // Then it is applied unchanged
    assert_eq!(lines_of(&relayed), expected);
}

#[test]
fn a_vault_identity_relayed_by_another_os_user_is_unchanged() {
    // Given a session whose project is assigned ada's vault account
    let (_dir, access) = a_daemon_where_ada_unlocked(ada_and_grace_held());
    let accounts = assigned("acct-ada");
    let identity = access.session_identity("s1", Some(&accounts));
    let expected = lines_of(&identity.git_environment);
    let scratch = tempfile::tempdir().unwrap();

    // When a relay running as another OS user applies it
    let relayed = identity.relayed_by(RelayUser::OtherUser, &scratch.path().join("logged-out-gh"));

    // Then it is applied unchanged: a vault identity carries no credential to protect
    assert_eq!(lines_of(&relayed), expected);
}

#[test]
fn a_daemon_side_operation_on_a_local_gh_session_reads_the_token_from_gh() {
    // Given gh logged in to github.com, holding a token
    let dir = tempfile::tempdir().unwrap();
    let gh = tddy_testing_commons::gh_cli::a_gh_cli(dir.path())
        .logged_in_as("ada", 101)
        .with_token("gho_ada_from_the_hosts_gh")
        .build();

    // When the daemon asks for a Local gh project's token as the session's OS user
    let token = local_gh_github_token(&the_gh_at(gh), &the_current_os_user(), GITHUB_COM_URL);

    // Then it is gh's
    assert_eq!(token, Ok("gho_ada_from_the_hosts_gh".to_string()));
}

// ── A missing identity is derived from the token, then persisted ────────────────────

/// Ada's account as a row linked before the provider identifiers existed: a token and a label,
/// no `subject_id`, no `subject`.
fn a_github_account_without_identifiers(account: &str) -> CredentialRecord {
    CredentialRecord {
        provider: github(),
        account: AccountId::new(account),
        label: "Ada's work account".to_string(),
        secret: SecretString::new("ghp_ada_token"),
        metadata: BTreeMap::new(),
        updated_at: 1_700_000_000,
        version: FIRST_VERSION,
    }
}

/// GitHub standing in for itself: asked with Ada's token, it answers Ada, user 101. A value, not
/// the network — the derivation takes its probe as one.
fn a_github_answering_ada() -> AccountIdentityProbe {
    Arc::new(|token: &str| {
        assert_eq!(token, "ghp_ada_token");
        Ok(LinkedIdentity {
            subject_id: "101".to_string(),
            login: "ada".to_string(),
        })
    })
}

/// GitHub refusing every question, as it would a revoked token.
fn a_github_answering_nothing() -> AccountIdentityProbe {
    Arc::new(|_: &str| {
        Err(
            "GitHub API GET https://api.github.com/user returned HTTP 401: Bad credentials"
                .to_string(),
        )
    })
}

#[test]
fn a_commit_through_an_account_without_identifiers_derives_and_persists_them() {
    // Given Ada's unlocked vault holding her account with no provider identifiers
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);
    let access = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION)
        .with_user_probe(a_github_answering_ada());

    // When her session's start resolves a project assigned to it
    let identity = access.session_identity("s1", Some(&assigned("acct-ada")));

    // Then the commits are hers, derived from the token — not refused
    assert_eq!(
        pair(&identity.git_environment, "GIT_AUTHOR_NAME"),
        Some("ada")
    );
    assert_eq!(
        pair(&identity.git_environment, "GIT_AUTHOR_EMAIL"),
        Some("101+ada@users.noreply.github.com")
    );
    // And the vault's record now carries the identifiers, so the next start resolves directly
    let restamped = vaults
        .get(ADA)
        .expect("Ada's vault is open")
        .get(&github(), &AccountId::new("acct-ada"))
        .expect("the vault reads")
        .expect("the record is still held");
    assert_eq!(
        restamped.metadata.get(META_SUBJECT_ID),
        Some(&"101".to_string())
    );
    assert_eq!(
        restamped.metadata.get(META_SUBJECT),
        Some(&"ada".to_string())
    );
}

#[tokio::test]
async fn a_derived_start_binds_a_handler_for_the_derived_account() {
    // Given Ada's unlocked vault holding her account with no provider identifiers
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);
    let access = access_with(Some(vaults), ADAS_SESSION).with_user_probe(a_github_answering_ada());

    // When her session's start resolves a project assigned to it
    let identity = access.session_identity("s1", Some(&assigned("acct-ada")));

    // Then the tools' token is hers: the start pinned her account, not a refusal
    let token = identity
        .github_credential
        .expect("a handler is bound")
        .github_token()
        .await;
    assert_eq!(token, Ok("ghp_ada_token".to_string()));
}

#[test]
fn a_commit_when_derivation_fails_is_refused_with_the_reason() {
    // Given Ada's unlocked vault holding her account with no provider identifiers, and a GitHub
    // that will not say who its token belongs to
    let (_dir, access) =
        a_daemon_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);
    let access = access.with_user_probe(a_github_answering_nothing());

    // When the commit path resolves a project assigned to it
    let refusal = access
        .acting_identity(&assigned("acct-ada"))
        .expect_err("there is no identity to commit under");

    // Then the refusal names the account, the missing key, GitHub's reason, and the remedy
    assert_eq!(
        refusal,
        SessionIdentityRefusal::Identity(IdentityError::DerivationFailed {
            provider: github(),
            account: AccountId::new("acct-ada"),
            missing: META_SUBJECT_ID,
            reason: "GitHub API GET https://api.github.com/user returned HTTP 401: Bad credentials"
                .to_string(),
        })
    );
    let message = refusal.to_string();
    assert!(message.contains("acct-ada"), "got: {message}");
    assert!(message.contains("401"), "got: {message}");
    assert!(message.contains("link the account again"), "got: {message}");
    // And the session still starts, under the checkout's identity, its tools refused alike
    let identity = access.session_identity("s1", Some(&assigned("acct-ada")));
    assert!(identity.git_environment.is_empty());
}

#[tokio::test]
async fn a_derivation_failure_binds_a_handler_that_refuses_with_the_reason() {
    // Given Ada's unlocked vault holding her account with no provider identifiers, and a GitHub
    // that will not say who its token belongs to
    let (_dir, access) =
        a_daemon_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);
    let access = access.with_user_probe(a_github_answering_nothing());

    // When her session's start resolves a project assigned to it
    let identity = access.session_identity("s1", Some(&assigned("acct-ada")));

    // Then the tools' request is refused with the derivation's reason
    let token = identity
        .github_credential
        .expect("a handler is bound")
        .github_token()
        .await;
    let refusal = token.expect_err("the start was refused");
    assert!(refusal.contains("acct-ada"), "got: {refusal}");
    assert!(refusal.contains("401"), "got: {refusal}");
}

// ── Reads never touch the identity ─────────────────────────────────────────────

#[test]
fn a_daemon_side_operation_reads_the_token_of_an_account_without_identifiers() {
    // Given Ada's unlocked vault holding her account with no provider identifiers
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);

    // When a daemon-side operation resolves the project's token (over the production probe,
    // which this path must never call — there is no network in this test)
    let token = project_github_token(
        &tddy_fs_testing::disk_fs(),
        Some(vaults),
        Arc::new(ada_is_ada),
        ADAS_SESSION,
        &assigned("acct-ada"),
    );

    // Then it is hers
    assert_eq!(token, Ok("ghp_ada_token".to_string()));
}

#[test]
fn a_token_only_resolution_never_asks_who_the_token_belongs_to() {
    // Given Ada's unlocked vault holding her account with no provider identifiers, and a probe
    // that fails the test if it is ever asked
    let (_dir, access) =
        a_daemon_where_ada_unlocked(vec![a_github_account_without_identifiers("acct-ada")]);
    let access = access.with_user_probe(Arc::new(|_: &str| -> Result<LinkedIdentity, String> {
        panic!("a read must never derive an identity")
    }));

    // When a read resolves the project's token
    let token = access
        .acting_token(&assigned("acct-ada"))
        .expect("ada is assigned");

    // Then it is hers, and the probe was never asked
    assert_eq!(token.account, AccountId::new("acct-ada"));
    assert_eq!(token.token, "ghp_ada_token");
}

#[test]
fn a_daemon_side_operation_on_a_local_gh_project_naming_no_host_is_refused_naming_its_url() {
    // Given gh logged in, and a Local gh project whose git URL is a local path
    let dir = tempfile::tempdir().unwrap();
    let gh = tddy_testing_commons::gh_cli::a_gh_cli(dir.path())
        .logged_in_as("ada", 101)
        .build();

    // When the daemon asks for its token
    let token = local_gh_github_token(&the_gh_at(gh), &the_current_os_user(), "/srv/git/alpha.git");

    // Then it is refused, naming the URL
    let refusal = token.expect_err("a path names no GitHub host");
    assert!(refusal.contains("/srv/git/alpha.git"), "got: {refusal}");
}

// --- Expired GitHub login (changeset docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md)

const BAD_CREDENTIALS: &str =
    "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials";

#[test]
fn a_session_with_vaults_but_no_sign_in_is_told_to_sign_in_again() {
    // Given vaults are wired, but the session holds no sign-in (resumed after a daemon restart)
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account("acct-ada", "ada", "101")]);
    let access = access_with(Some(vaults), "");

    // When a PR read resolves the project's token
    let refusal = access.acting_token(&assigned("acct-ada")).err();

    // Then it is told to sign in again — not that no vault is available
    assert_eq!(refusal, Some(SessionIdentityRefusal::NoSignIn));
    assert!(SessionIdentityRefusal::NoSignIn
        .to_string()
        .contains("sign in again"));
}

#[test]
fn a_reported_github_rejection_is_recorded_against_the_vault_owner() {
    // Given Ada's session resolved her token
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account("acct-ada", "ada", "101")]);
    let access = access_with(Some(Arc::clone(&vaults)), ADAS_SESSION);

    // When GitHub answers 401 to a call made with it
    access.report_github_rejection(BAD_CREDENTIALS);

    // Then the rejection is recorded against Ada, for GetAuthStatus to report
    assert_eq!(
        vaults.github_rejection(ADA).as_deref(),
        Some(BAD_CREDENTIALS)
    );
}

#[test]
fn a_token_github_rejected_is_refused_naming_the_401_and_sign_in_again() {
    // Given GitHub has rejected Ada's token since she last signed in
    let (_dir, vaults) =
        vaults_where_ada_unlocked(vec![a_github_account("acct-ada", "ada", "101")]);
    vaults.record_github_rejection(ADA, BAD_CREDENTIALS);
    let access = access_with(Some(vaults), ADAS_SESSION);

    // When a tool resolves the token again
    let refusal = access
        .acting_token(&assigned("acct-ada"))
        .err()
        .map(|r| r.to_string());

    // Then the refusal names GitHub's 401 and asks for a fresh sign-in
    let refusal = refusal.expect("a rejected token is not handed out again");
    assert!(refusal.contains("HTTP 401"), "{refusal}");
    assert!(refusal.contains("sign in again"), "{refusal}");
}
