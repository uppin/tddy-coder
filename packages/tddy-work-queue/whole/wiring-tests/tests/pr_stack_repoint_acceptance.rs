//! Acceptance: repointing a single planned node after a predecessor merged.
//!
//! `repoint_work_item` drops merged parents from the node, rebases the node's local branch
//! onto the effective base (skipped when the branch isn't local), and re-targets the open GitHub
//! PR's base — the same primitives the propagation engine uses, applied to one node so
//! the web Repoint control and the agent repoint converge.
//!
//! These cases pass `target_base_branch = None`, which selects that original drop-merged-parents rule.
//! The explicit-target rule is covered by `work_queue_repoint_dead_end_acceptance.rs`.
//!
//! PRD: docs/ft/coder/pr-stack-live-status.md § capability 4.

use std::path::Path;
use std::sync::Mutex;

use tddy_changeset_api::api::changeset::{Changeset, GithubPrStatus, WorkItem, WorkQueue};
use tddy_github_api::api::pr_api::{GithubPrApi, PrLookupOutcome, PrRef, PrState, PrView};
use tddy_work_queue::api::items::SessionWorkQueue;
use tddy_work_queue::item_ops::repoint_work_item;

/// The session stack at `dir`, read and written on disk.
fn session(dir: &Path) -> SessionWorkQueue<'_> {
    SessionWorkQueue {
        fs: tddy_fs_testing::disk_fs(),
        session_dir: dir,
    }
}

// --- a fake GitHub PR API that records base re-targeting ---------------------

struct FakeGithub {
    patched_bases: Mutex<Vec<(u64, String)>>,
}

impl FakeGithub {
    fn new() -> Self {
        Self {
            patched_bases: Mutex::new(Vec::new()),
        }
    }
}

impl GithubPrApi for FakeGithub {
    fn get_open_pr(
        &self,
        _head_branch: &str,
    ) -> Result<Option<PrRef>, tddy_session_store_api::api::error::WorkflowError> {
        Ok(Some(PrRef {
            number: 42,
            head_sha: "sha42".to_string(),
            base_branch: "feature/x/n1".to_string(),
            url: "https://github.com/acme/repo/pull/42".to_string(),
        }))
    }
    fn get_pr_by_head(&self, _head_branch: &str) -> PrLookupOutcome {
        PrLookupOutcome::Found(PrView {
            number: 42,
            url: "https://github.com/acme/repo/pull/42".to_string(),
            state: PrState::Open,
        })
    }
    fn merge_pr(
        &self,
        _number: u64,
    ) -> Result<String, tddy_session_store_api::api::error::WorkflowError> {
        Ok("merge-sha".to_string())
    }
    fn patch_pr_base(
        &self,
        number: u64,
        new_base: &str,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        self.patched_bases
            .lock()
            .unwrap()
            .push((number, new_base.to_string()));
        Ok(())
    }
    fn create_pr(
        &self,
        _head: &str,
        _base: &str,
        _title: &str,
        _body: &str,
    ) -> Result<u64, tddy_session_store_api::api::error::WorkflowError> {
        Ok(99)
    }
    fn disable_auto_merge(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Ok(())
    }
    fn close_pr(
        &self,
        _number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        Ok(())
    }
}

// --- builders ---------------------------------------------------------------

fn a_node(node_id: &str, branch: &str, parents: &[&str]) -> WorkItem {
    WorkItem {
        node_id: node_id.to_string(),
        title: node_id.to_string(),
        description: String::new(),
        branch_suggestion: None,
        branch: Some(branch.to_string()),
        session_id: Some(format!("session-for-{node_id}")),
        parents: parents.iter().map(|p| p.to_string()).collect(),
        pr_status: Some(GithubPrStatus {
            phase: "open".to_string(),
            url: Some(format!("https://github.com/acme/repo/pull/{node_id}")),
            error: None,
        }),
        child_state: None,
        internal_status: None,
        display_order: None,
        ..Default::default()
    }
}

fn a_merged_node(node_id: &str, branch: &str) -> WorkItem {
    WorkItem {
        pr_status: Some(GithubPrStatus {
            phase: "merged".to_string(),
            url: None,
            error: None,
        }),
        ..a_node(node_id, branch, &[])
    }
}

fn write_stack(dir: &Path, nodes: Vec<WorkItem>) {
    let cs = Changeset {
        ..Changeset::default()
    };
    let cs_stack = Some(WorkQueue {
        version: 1,
        nodes,
        ..Default::default()
    });
    tddy_changeset_fixtures::work_queue_fixtures::write_changeset_with_stack(
        tddy_fs_testing::disk_fs(),
        dir,
        cs,
        cs_stack.clone(),
    );
}

// --- tests ------------------------------------------------------------------

#[test]
fn repoint_work_item_drops_a_merged_parent_from_the_node_parents() {
    // Given — n2 depends on n1 (merged) and n3 (still open); its branch is remote-only here so the
    // git rebase is skipped and the test stays deterministic.
    let tmp = tddy_changeset_fixtures::work_queue_fixtures::a_stack_session_dir(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    let dir = tmp.path();
    write_stack(
        dir,
        vec![
            a_merged_node("n1", "feature/x/n1"),
            a_node("n3", "feature/x/n3", &[]),
            a_node("n2", "feature/x/n2", &["n1", "n3"]),
        ],
    );
    let gh = FakeGithub::new();

    // When
    repoint_work_item(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &session(dir),
        dir,
        &tddy_work_queue::api::items::RepointRequest {
            node_id: "n2",
            default_branch: "master",
            target_base_branch: None,
        },
        &gh,
    )
    .expect("repoint should succeed");

    // Then — the merged parent n1 is gone; the open parent n3 remains
    let loaded = tddy_changeset_fixtures::work_queue_fixtures::stack_on_disk(
        tddy_fs_testing::disk_fs(),
        dir,
    );
    assert_eq!(loaded.node("n2").unwrap().parents, vec!["n3".to_string()]);
}

#[test]
fn repoint_work_item_retargets_the_open_pr_base_to_the_effective_base() {
    // Given — n2's only parent n1 has merged, so its effective base becomes the stack default
    let tmp = tddy_changeset_fixtures::work_queue_fixtures::a_stack_session_dir(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    );
    let dir = tmp.path();
    write_stack(
        dir,
        vec![
            a_merged_node("n1", "feature/x/n1"),
            a_node("n2", "feature/x/n2", &["n1"]),
        ],
    );
    let gh = FakeGithub::new();

    // When
    repoint_work_item(
        &tddy_workspace_bins::git_stub::git_program(),
        &tddy_git::GitCli,
        &session(dir),
        dir,
        &tddy_work_queue::api::items::RepointRequest {
            node_id: "n2",
            default_branch: "master",
            target_base_branch: None,
        },
        &gh,
    )
    .expect("repoint should succeed");

    // Then — the open PR (#42) is re-based onto the stack default branch on GitHub
    assert_eq!(
        gh.patched_bases.lock().unwrap().as_slice(),
        &[(42, "master".to_string())]
    );
}
