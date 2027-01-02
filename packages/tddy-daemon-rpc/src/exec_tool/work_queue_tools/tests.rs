use pretty_assertions::assert_eq;
use tddy_changeset_fixtures::work_queue_fixtures::{a_stack_host, A_PROJECT};
use tddy_changeset_format::changeset::{Changeset, WorkItem, WorkQueue};

use super::ops;
use super::AttachedEngine;
use super::*;

// ── Reads through an account that predates the provider identifiers ────────────────

use std::sync::Arc;

use tddy_credentials_api::api::{
    AccountId, CredentialRecord, CredentialVaults, ProviderId, SecretString, FIRST_VERSION,
};
use tddy_credentials_testing::InMemoryVaults;
use tddy_github_api::api::pr_api::{
    CheckRun, CheckStatus, PrDetail, PrFile, PrIssueComment, PrLookupOutcome, PrRef, PrReview,
    PrReviewComment, PrSearchHit, PrSearchQuery, PrState,
};
use tddy_projects::project_storage::{
    write_projects_on, AccountAssignment, ProjectData, ProjectLifecycle,
};
use tddy_tool_engine_session_tools::work_queue_tools::PrAddress;

/// Ada's account as a row linked before the provider identifiers existed: a token and a label,
/// no `subject_id`, no `subject`.
fn a_github_account_without_identifiers() -> CredentialRecord {
    CredentialRecord {
        provider: ProviderId::new("github"),
        account: AccountId::new("acct-ada"),
        label: "Ada's work account".to_string(),
        secret: SecretString::new("ghp_ada_token"),
        metadata: Default::default(),
        updated_at: 1_700_000_000,
        version: FIRST_VERSION,
    }
}

/// Vaults holding Ada's identifier-less account, unlocked; and access to them as her session.
fn access_to_ada_s_vault_without_identifiers() -> (Arc<InMemoryVaults>, SessionAccountAccess) {
    let vaults = InMemoryVaults::open_for("ada", vec![a_github_account_without_identifiers()]);
    let access = SessionAccountAccess::new(
        &tddy_fs_testing::disk_fs(),
        Some(vaults.clone()),
        Arc::new(|token: &str| (token == "session-token-for-ada").then(|| "ada".to_string())),
        "session-token-for-ada",
    );
    (vaults, access)
}

/// GitHub serving pull request 7, and nothing else.
#[derive(Clone)]
struct APrSeven;

fn pr_seven() -> PrDetail {
    PrDetail {
        number: 7,
        url: "https://github.com/acme/alpha/pull/7".to_string(),
        title: "Add the thing".to_string(),
        body: "It adds the thing.".to_string(),
        state: PrState::Open,
        base_branch: "main".to_string(),
        head_branch: "feature/alpha/n1".to_string(),
        head_sha: "abc123".to_string(),
        merge_commit_sha: None,
        mergeable: Some(true),
        mergeable_state: "clean".to_string(),
        additions: 10,
        deletions: 2,
        changed_files: 1,
    }
}

#[async_trait::async_trait]
impl WorkQueueGithubClients for APrSeven {
    fn client_for(&self, _repo: &str, _token: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    fn client_without_credential(&self, _repo: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    async fn stack_membership(
        &self,
        _repo_dir: &std::path::Path,
        _branch: &str,
    ) -> Option<Vec<String>> {
        None
    }
}

fn unserved(what: &str) -> tddy_session_store_api::api::error::WorkflowError {
    tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
        "the stand-in GitHub serves no {what}"
    ))
}

impl GithubPrApi for APrSeven {
    fn get_open_pr(
        &self,
        _head_branch: &str,
    ) -> Result<Option<PrRef>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(None)
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::NotFound
    }
    fn merge_pr(
        &self,
        _number: u64,
    ) -> Result<String, tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("merge"))
    }
    fn patch_pr_base(
        &self,
        _number: u64,
        _new_base: &str,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("repoint"))
    }
    fn create_pr(
        &self,
        _head: &str,
        _base: &str,
        _title: &str,
        _body: &str,
    ) -> Result<u64, tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("PR creation"))
    }
    fn disable_auto_merge(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("auto-merge"))
    }
    fn close_pr(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("close"))
    }
}

impl GithubPrInsightApi for APrSeven {
    fn get_pr(
        &self,
        number: u64,
    ) -> Result<PrDetail, tddy_session_store_api::api::error::WorkflowError> {
        if number == 7 {
            Ok(pr_seven())
        } else {
            Err(unserved("that PR"))
        }
    }
    fn list_pr_files(
        &self,
        _number: u64,
    ) -> Result<Vec<PrFile>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Vec::new())
    }
    fn list_check_runs(
        &self,
        _head_sha: &str,
    ) -> Result<Vec<CheckRun>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(vec![CheckRun {
            id: 1,
            name: "build".to_string(),
            status: CheckStatus::Completed,
            conclusion: "success".to_string(),
            started_at: None,
            completed_at: None,
            details_url: String::new(),
        }])
    }
    fn list_reviews(
        &self,
        _number: u64,
    ) -> Result<Vec<PrReview>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Vec::new())
    }
    fn list_review_comments(
        &self,
        _number: u64,
    ) -> Result<Vec<PrReviewComment>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Vec::new())
    }
    fn list_issue_comments(
        &self,
        _number: u64,
    ) -> Result<Vec<PrIssueComment>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Vec::new())
    }
    fn search_prs(
        &self,
        _query: &PrSearchQuery,
    ) -> Result<Vec<PrSearchHit>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Vec::new())
    }
    fn patch_pr_title_body(
        &self,
        _number: u64,
        _title: Option<&str>,
        _body: Option<&str>,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(unserved("title/body edit"))
    }
}

/// A host whose project is vault-backed (not Local gh), assigned to Ada's account, and whose
/// fixture queue `owner` owns.
struct VaultBackedHost {
    host: tddy_changeset_fixtures::work_queue_fixtures::AStackHost,
    vaults: Arc<InMemoryVaults>,
    access: SessionAccountAccess,
}

fn a_vault_backed_host() -> VaultBackedHost {
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    host.orchestrator("owner", a_queue_linking(None));
    let (vaults, access) = access_to_ada_s_vault_without_identifiers();
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &host.projects_dir(),
        &[ProjectData {
            project_id: A_PROJECT.to_string(),
            name: "Alpha".to_string(),
            git_url: "https://github.com/acme/alpha.git".to_string(),
            main_repo_path: host.base().join("repos").display().to_string(),
            main_branch_ref: None,
            remote_name: None,
            host_repo_paths: Default::default(),
            accounts: vec![AccountAssignment {
                provider: "github".to_string(),
                account_id: "acct-ada".to_string(),
            }],
            local_gh: false,
            home_session_id: None,
            orchestrator_defaults: None,
            lifecycle: ProjectLifecycle::default(),
        }],
    )
    .expect("the project row is written");
    VaultBackedHost {
        host,
        vaults,
        access,
    }
}

impl VaultBackedHost {
    fn github(&self) -> GithubSource {
        GithubSource {
            fs: self.host.fs(),
            git: tddy_workspace_bins::git_stub::git_resolver(),
            host_git: Some(tddy_git_testing::repo_git()),
            projects_dir: self.host.projects_dir(),
            project_id: A_PROJECT.to_string(),
            os_user: "somebody".to_string(),
            identity: self.access.clone(),
            github_cli: Arc::new(tddy_host_service::GithubCli::on_spawn_child_path(
                tddy_fs_testing::disk_fs(),
                Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                    tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
                    tddy_fs_testing::disk_fs(),
                )),
            )),
            clients: Some(Arc::new(APrSeven)),
        }
    }

    fn env(&self, queue_id: Option<&str>) -> ops::OpEnv {
        ops::OpEnv {
            store: self.host.store(),
            project_id: A_PROJECT.to_string(),
            queue_id: queue_id.map(str::to_string),
            sessions_base: self.host.base().to_path_buf(),
            engine: AttachedEngine::holding(Arc::new(
                crate::work_queue::scripted_engine::ScriptedEngine,
            )),
        }
    }
}

#[test]
fn a_pr_read_through_an_account_without_identifiers_answers() {
    // Given a vault-backed project assigned to Ada's identifier-less account
    let world = a_vault_backed_host();

    // When work_pr_read reads pull request 7 by number
    let answer = ops::run(
        &tddy_fs_testing::disk_fs(),
        &world.env(None),
        &world.github(),
        WorkQueueOp::ReadPr {
            pr: PrAddress::Number(7),
            include_files: false,
        },
    )
    .expect("a read needs no commit identity");

    // Then it is PR 7's view
    assert_eq!(answer["number"], serde_json::json!(7));
    assert_eq!(answer["title"], serde_json::json!("Add the thing"));
}

#[test]
fn assigning_a_pr_through_an_account_without_identifiers_records_it() {
    // Given a vault-backed project assigned to Ada's identifier-less account, and n1 unassigned
    let world = a_vault_backed_host();

    // When work_item_assign_pr assigns pull request 7 to n1
    ops::run(
        &tddy_fs_testing::disk_fs(),
        &world.env(Some("owner")),
        &world.github(),
        WorkQueueOp::AssignPr {
            item_id: "n1".to_string(),
            pull_number: 7,
        },
    )
    .expect("an assign needs no commit identity");

    // Then n1 records PR 7's own URL and head branch — never refused for want of an identity
    let node = world
        .host
        .store()
        .read(A_PROJECT, "owner")
        .expect("the queue reads")
        .stack
        .node("n1")
        .expect("n1 is planned")
        .clone();
    let assigned = node.pr.expect("n1 records its PR");
    assert_eq!(assigned.number, 7);
    assert_eq!(
        assigned.url,
        "https://github.com/acme/alpha/pull/7".to_string()
    );
    assert_eq!(assigned.head_branch, "feature/alpha/n1".to_string());
}

fn a_queue_linking(child: Option<&str>) -> WorkQueue {
    WorkQueue {
        version: 1,
        nodes: vec![WorkItem {
            node_id: "n1".to_string(),
            title: "Store".to_string(),
            session_id: child.map(str::to_string),
            ..WorkItem::default()
        }],
        ..Default::default()
    }
}

#[test]
fn a_session_owning_a_queue_is_its_owner_whatever_its_role() {
    // Given a session with no orchestrator role that owns a queue
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    host.orchestrator("owner", a_queue_linking(None));

    // When it is read
    let caller = work_queue_caller_of(&tddy_fs_testing::disk_fs(), host.base(), "owner").unwrap();

    // Then it is the owner of its project's queue
    assert_eq!(
        caller,
        Some((
            WorkQueueCaller {
                session_id: "owner".to_string(),
                project_id: A_PROJECT.to_string(),
            },
            WorkQueueAccess::Owner
        ))
    );
}

#[test]
fn an_orchestrator_role_session_owning_no_queue_has_no_access() {
    // Given a project-home session that owns no queue (access never reads the role)
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));
    let dir = host.session("main", Changeset::default());
    let mut meta = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &dir,
    )
    .unwrap();
    meta.session_role = Some("project-home".to_string());
    tddy_changeset_api::api::session_metadata::write_session_metadata_on(
        &tddy_fs_testing::DiskFs,
        &dir,
        &meta,
    )
    .unwrap();

    // When it is read
    let caller = work_queue_caller_of(&tddy_fs_testing::disk_fs(), host.base(), "main").unwrap();

    // Then it has none
    assert_eq!(caller, None);
}

// --- Expired GitHub login (changeset docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md, D3)

/// GitHub answering 401 "Bad credentials" to a call made with the vault's token.
#[derive(Clone)]
struct A401Github;

const A401_PROBLEM: &str = "GitHub API GET https://api.github.com/repos/acme/alpha/pulls/7 returned HTTP 401: Bad credentials";

fn rejected() -> tddy_session_store_api::api::error::WorkflowError {
    tddy_session_store_api::api::error::WorkflowError::WriteFailed(A401_PROBLEM.to_string())
}

#[async_trait::async_trait]
impl WorkQueueGithubClients for A401Github {
    fn client_for(&self, _repo: &str, _token: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    fn client_without_credential(&self, _repo: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.clone())
    }

    async fn stack_membership(
        &self,
        _repo_dir: &std::path::Path,
        _branch: &str,
    ) -> Option<Vec<String>> {
        None
    }
}

impl GithubPrApi for A401Github {
    fn get_open_pr(
        &self,
        _head_branch: &str,
    ) -> Result<Option<PrRef>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::NotFound
    }
    fn merge_pr(
        &self,
        _number: u64,
    ) -> Result<String, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn patch_pr_base(
        &self,
        _number: u64,
        _new_base: &str,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn create_pr(
        &self,
        _head: &str,
        _base: &str,
        _title: &str,
        _body: &str,
    ) -> Result<u64, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn disable_auto_merge(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn close_pr(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
}

impl GithubPrInsightApi for A401Github {
    fn get_pr(
        &self,
        _number: u64,
    ) -> Result<PrDetail, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn list_pr_files(
        &self,
        _number: u64,
    ) -> Result<Vec<PrFile>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn list_check_runs(
        &self,
        _head_sha: &str,
    ) -> Result<Vec<CheckRun>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn list_reviews(
        &self,
        _number: u64,
    ) -> Result<Vec<PrReview>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn list_review_comments(
        &self,
        _number: u64,
    ) -> Result<Vec<PrReviewComment>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn list_issue_comments(
        &self,
        _number: u64,
    ) -> Result<Vec<PrIssueComment>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn search_prs(
        &self,
        _query: &PrSearchQuery,
    ) -> Result<Vec<PrSearchHit>, tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
    fn patch_pr_title_body(
        &self,
        _number: u64,
        _title: Option<&str>,
        _body: Option<&str>,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Err(rejected())
    }
}

#[test]
fn a_401_from_a_vault_backed_read_is_recorded_against_the_vault_owner() {
    // Given a vault-backed project, and GitHub answering 401 to a call made with its token
    let world = a_vault_backed_host();
    let github = GithubSource {
        clients: Some(Arc::new(A401Github)),
        ..world.github()
    };

    // When a PR read fails with GitHub's answer
    let refusal = ops::run(
        &tddy_fs_testing::disk_fs(),
        &world.env(None),
        &github,
        WorkQueueOp::ReadPr {
            pr: PrAddress::Number(7),
            include_files: false,
        },
    )
    .expect_err("a 401 is still an error for the caller");

    // Then the caller still gets GitHub's answer, and the rejection is recorded against Ada —
    // what GetAuthStatus reports as sign-in-again (the error's display text, which carries
    // GitHub's answer)
    assert!(refusal.contains("HTTP 401"), "{refusal}");
    let expected = rejected().to_string();
    assert!(expected.contains(A401_PROBLEM), "{expected}");
    assert_eq!(
        world.vaults.github_rejection("ada").as_deref(),
        Some(expected.as_str())
    );
}

#[test]
fn a_session_with_no_record_is_refused_rather_than_read_as_ordinary() {
    // Given a session id with nothing on disk
    let host = a_stack_host(std::sync::Arc::new(tddy_fs_testing::DiskFs));

    // When it is read
    let refusal = work_queue_caller_of(&tddy_fs_testing::disk_fs(), host.base(), "ghost")
        .expect_err("its access cannot be known");

    // Then it is refused as permission denied, naming the session
    assert_eq!(refusal.code(), tddy_rpc::Code::PermissionDenied);
    assert!(refusal.message().contains("ghost"), "{}", refusal.message());
}
