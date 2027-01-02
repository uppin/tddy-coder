//! `#pr-groups` 3/5: the GitHub inbox reads a vault-account project with that project's token,
//! whatever order the daemon's host builders run in.
//!
//! The daemon installs the trunk watch (`with_trunk_watch`) before it attaches its credential vaults
//! (`with_credential_vaults`, in `install_session_host`). The watch's project source used to keep a
//! copy of the host taken before the vaults existed, so every vault-backed inbox read — the work
//! queue's PR status and checks, the trunk subscription, the PR tab — failed with "no credential
//! vault is available to this session start".
//!
//! Changeset: docs/dev/1-WIP/2026-12-03-trunk-watch-vaults.md

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tddy_accounts_records::{META_SUBJECT, META_SUBJECT_ID, PROVIDER_GITHUB};
use tddy_credentials::{
    AccountId, CredentialRecord, CredentialStore, ProviderId, SecretString, SessionVaults,
    FIRST_VERSION,
};
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_session_lifecycle::connection_service::{DaemonSessionHost, HostLiveness};
use tddy_session_lifecycle::test_util::TEST_TOKEN;
use tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests;

const PROJECT: &str = "11111111-2222-4333-8444-555555555555";
const OWNER: &str = "testuser";
const PASSPHRASE: &str = "correct horse battery staple";
const SESSION: &str = "01a23b7e-0000-7000-8000-000000000001";

fn current_username() -> String {
    std::env::var("USER").expect("USER must be set to resolve the target account")
}

/// The owner's vault, unlocked, holding ada's GitHub account.
fn vaults_holding_ada(dir: &Path) -> Arc<SessionVaults> {
    let passphrase = SecretString::new(PASSPHRASE);
    let store = CredentialStore::create_on(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        &CredentialStore::path_in(dir, OWNER),
        &passphrase,
        OWNER,
    )
    .expect("the owner's vault is created");
    store
        .put(CredentialRecord {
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
        })
        .unwrap();
    let vaults = Arc::new(SessionVaults::new(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        dir,
    ));
    vaults.unlock(OWNER, &passphrase).unwrap();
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

/// A daemon host for the owner, its vaults not attached yet.
fn a_host(data_dir: &Path) -> DaemonSessionHost {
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
}

fn with_the_trunk_watch(host: DaemonSessionHost) -> DaemonSessionHost {
    host.with_trunk_watch(
        Arc::new(SessionNotificationBus::new()),
        Arc::new(HostLiveness::new()),
        tddy_git_testing::no_git_plumbing(),
        tddy_session_lifecycle::test_util::a_github_never_read(),
    )
}

#[test]
fn a_host_given_vaults_after_its_trunk_watch_reads_a_vault_projects_prs_with_its_token() {
    // Given — the daemon's production order: the trunk watch first, the vaults after
    let data_dir = tempfile::tempdir().unwrap();
    let vault_dir = tempfile::tempdir().unwrap();
    register_a_vault_project(data_dir.path());
    let host = with_the_trunk_watch(a_host(data_dir.path()))
        .with_credential_vaults(vaults_holding_ada(vault_dir.path()));

    // When — a work queue's status asks where to read the project's pull requests
    let site = host.site_for_session(&current_username(), SESSION, PROJECT, TEST_TOKEN);

    // Then — the inbox is reached with the project's account, not refused for want of a vault
    let refusal = site.err().map(|status| status.message().to_string());
    assert_eq!(refusal, None, "the project's vault account reads its PRs");
}

#[test]
fn a_host_without_vaults_still_refuses_with_no_credential_vault() {
    // Given — a daemon that has no credential vaults at all
    let data_dir = tempfile::tempdir().unwrap();
    register_a_vault_project(data_dir.path());
    let host = with_the_trunk_watch(a_host(data_dir.path()));

    // When
    let site = host.site_for_session(&current_username(), SESSION, PROJECT, TEST_TOKEN);

    // Then
    let refusal = site.err().map(|status| status.message().to_string());
    assert!(
        refusal
            .as_deref()
            .is_some_and(|message| message.contains("no credential vault")),
        "a daemon without vaults names the missing vault: {refusal:?}"
    );
}

#[test]
fn a_host_given_vaults_before_its_trunk_watch_reads_a_vault_projects_prs_with_its_token() {
    // Given — the order that always worked: the positive control for the fixture above
    let data_dir = tempfile::tempdir().unwrap();
    let vault_dir = tempfile::tempdir().unwrap();
    register_a_vault_project(data_dir.path());
    let host = with_the_trunk_watch(
        a_host(data_dir.path()).with_credential_vaults(vaults_holding_ada(vault_dir.path())),
    );

    // When
    let site = host.site_for_session(&current_username(), SESSION, PROJECT, TEST_TOKEN);

    // Then
    let refusal = site.err().map(|status| status.message().to_string());
    assert_eq!(refusal, None, "the project's vault account reads its PRs");
}
