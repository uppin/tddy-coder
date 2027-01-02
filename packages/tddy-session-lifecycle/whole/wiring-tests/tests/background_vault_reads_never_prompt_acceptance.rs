//! Acceptance (`#vault-prompt` 5/5): a background read of a vault-account project — the trunk
//! watch and the work queue's PR status reading the GitHub inbox — never asks for the vault's
//! passphrase, even on a daemon that has a vault settle installed. It stays refused while the vault
//! is locked, with today's reason; only the interactive reads (the agent's `github-token`, the
//! work-item and work-queue tools, a resume) ask.
//!
//! Real host, real vaults on disk (created, then a fresh `SessionVaults`: locked, as after a
//! restart), and a vault settle whose asker counts every ask.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-mid-session.md

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_accounts::vault_gate::{VaultPassphraseAsker, VaultPassphraseRequest};
use tddy_accounts::DaemonVaultGate;
use tddy_accounts_records::{META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB};
use tddy_agent_launch::session_vault_settle::SessionVaultSettle;
use tddy_credentials::{
    AccountId, CredentialRecord, ProviderId, SecretString, SessionVaults, UnlockThrottle,
    VaultState, FIRST_VERSION,
};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_session_lifecycle::connection_service::{DaemonSessionHost, HostLiveness};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_ssh_key_api::api::{AskpassOutcome, Passphrase};
use tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests;

const PROJECT: &str = "11111111-2222-4333-8444-555555555555";
const OWNER: &str = "testuser";
const PASSPHRASE: &str = "correct horse battery staple";
const SESSION: &str = "01a23b7e-0000-7000-8000-000000000001";

fn current_username() -> String {
    std::env::var("USER").expect("USER must be set to resolve the target account")
}

/// An owner who would answer, counting every time they are asked.
#[derive(Default)]
struct ACountingOwner(AtomicUsize);

#[async_trait]
impl VaultPassphraseAsker for ACountingOwner {
    async fn ask(&self, _request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        self.0.fetch_add(1, Ordering::SeqCst);
        AskpassOutcome::Answer(Passphrase::from_plaintext(PASSPHRASE.as_bytes().to_vec()))
    }
}

/// The owner's vault, holding ada's GitHub account, after a restart: locked.
fn locked_vaults_holding_ada(dir: &Path) -> Arc<SessionVaults> {
    let before_restart = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir);
    before_restart
        .retain(
            OWNER,
            CredentialRecord {
                provider: ProviderId::new(PROVIDER_GITHUB),
                account: AccountId::new("acct-ada"),
                label: "ada's account".to_string(),
                secret: SecretString::new("ghp_ada_token"),
                metadata: BTreeMap::from([
                    (META_SUBJECT_ID.to_string(), "101".to_string()),
                    (META_SUBJECT.to_string(), "ada".to_string()),
                ]),
                updated_at: 1_700_000_000,
                version: FIRST_VERSION,
            },
        )
        .unwrap();
    before_restart
        .create(OWNER, &SecretString::new(PASSPHRASE))
        .unwrap();
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        dir,
    ));
    assert_eq!(vaults.state(OWNER), VaultState::Locked);
    vaults
}

/// A project on github.com read with ada's vault account (not the host's `gh`).
fn register_a_vault_project(data_dir: &Path) {
    let projects_dir = data_dir.join("projects");
    std::fs::create_dir_all(&projects_dir).unwrap();
    std::fs::write(
        projects_dir.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {PROJECT}\n    name: app\n    git_url: \"https://github.com/acme/app.git\"\n    main_repo_path: {}\n    accounts:\n      - provider: {PROVIDER_GITHUB}\n        account_id: acct-ada\n",
            data_dir.display()
        ),
    )
    .unwrap();
}

/// The owner's daemon host, with its trunk watch, its locked vaults and a settle asking `owner`.
fn a_host_with_a_vault_settle(
    data_dir: &Path,
    vaults: Arc<SessionVaults>,
    owner: Arc<ACountingOwner>,
) -> DaemonSessionHost {
    let config_dir = tempfile::tempdir().unwrap();
    let config_path = config_dir.path().join("daemon.yaml");
    std::fs::write(
        &config_path,
        "livekit:\n  url: ws://127.0.0.1:1\n  api_key: dummy-key\n  api_secret: dummy-secret\n",
    )
    .unwrap();
    std::fs::write(
        config_dir.path().join("users.yaml"),
        format!(
            "- github_user: \"{OWNER}\"\n  os_user: \"{}\"\n",
            current_username()
        ),
    )
    .unwrap();
    let config =
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &config_path).expect("config must parse");
    let base = data_dir.to_path_buf();
    let gate = DaemonVaultGate::new(
        vaults.clone(),
        Arc::new(UnlockThrottle::default()),
        "workstation",
    );
    let settle = SessionVaultSettle::new(Arc::new(gate), Some(owner));
    DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(base.clone())),
        data_dir.to_path_buf(),
        Arc::new(|token| (token == TEST_TOKEN).then(|| OWNER.to_string())),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
        Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
        Arc::new(
            tddy_session_lifecycle::claude_cli_session::CliSessionManager::new(
                tddy_fs_testing::disk_fs(),
            ),
        ),
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_host_git(std::sync::Arc::new(tddy_git::GitCli))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
    .with_trunk_watch(
        Arc::new(SessionNotificationBus::new()),
        Arc::new(HostLiveness::new()),
        tddy_git_testing::no_git_plumbing(),
        tddy_session_lifecycle::test_util::a_github_never_read(),
    )
    .with_credential_vaults(vaults)
    .with_session_vault_settle(settle)
}

#[test]
fn a_background_pr_read_on_a_locked_vault_is_refused_and_never_asks() {
    // Given a daemon with a vault settle installed, its owner's vault locked
    let data_dir = tempfile::tempdir().unwrap();
    let vault_dir = tempfile::tempdir().unwrap();
    register_a_vault_project(data_dir.path());
    let vaults = locked_vaults_holding_ada(vault_dir.path());
    let owner = Arc::new(ACountingOwner::default());
    let host = a_host_with_a_vault_settle(data_dir.path(), Arc::clone(&vaults), Arc::clone(&owner));

    // When the trunk watch and the work queue's PR status ask where to read the project's PRs
    let site = host.site_for_session(&current_username(), SESSION, PROJECT, TEST_TOKEN);

    // Then the read is refused naming the locked vault, as today, nobody was asked, and the vault
    // is still locked
    let refusal = site.err().map(|status| status.message().to_string());
    assert!(
        refusal
            .as_deref()
            .is_some_and(|message| message.contains("locked")),
        "a background read on a locked vault is refused naming it: {refusal:?}"
    );
    assert_eq!(
        (owner.0.load(Ordering::SeqCst), vaults.state(OWNER)),
        (0, VaultState::Locked)
    );
}
