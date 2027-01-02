//! A stand-in work queue engine for this crate's unit tests, whose real one is injected at the
//! composition root. It answers only what those tests ask of it; every other method panics naming
//! itself, so a test never passes on an answer nothing scripted.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_format::changeset::MergeMethod;
use tddy_changeset_format::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_fs_contract::Fs;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;
use tddy_github_api::api::pr_api::{GithubPrApi, GithubPrInsightApi, PrSearchHit};
use tddy_github_inbox_api::api::{GithubInboxReads, RepoSlug};
use tddy_service_interface::proto::work_queue::{
    PrStatusView, WorkItemStatus, WorkQueueStatusView,
};
use tddy_session_store_api::api::error::WorkflowError;
use tddy_work_queue_api::api::chain_health::ItemChainHealth;
use tddy_work_queue_api::api::engine::{
    ChainHealthSite, CommitFlowReads, QueueBranches, QueueHome, QueueItems, QueueLanding,
    QueueReads,
};
use tddy_work_queue_api::api::items::{
    AddWorkItemInput, AdoptedPrFacts, DeletedNode, OpenPrInput, PullBaseReport, PullBaseRequest,
    RepointRequest, SessionWorkQueue, StoredWorkQueue, UpdateWorkItemInput,
};
use tddy_work_queue_api::api::landing::{
    EngineRefusal, LandItem, LandReport, PropagateRequest, Propagated, QueueGit, QueueGithub,
};
use tddy_work_queue_api::api::pull_requests::{PrCommentsView, PrReadView, PrSearchInput};
use tddy_work_queue_rules::lineage::{LineEndpoint, QueueGraph};
use tddy_work_queue_rules::node_views::NodeView;
use tddy_work_queue_rules::waves::QueueWaves;

fn unscripted(method: &str) -> ! {
    panic!("the scripted engine was asked for {method}, which no test scripts")
}

/// Scripted: [`QueueItems::delete_work_item`], [`QueueItems::adopt_pr_as_stack_node`],
/// [`QueueReads::work_queue_status_view`] and [`QueueReads::read_pr`].
#[derive(Default)]
pub(crate) struct ScriptedEngine;

impl QueueItems for ScriptedEngine {
    fn add_work_item(&self, _: QueueHome<'_>, _: AddWorkItemInput) -> Result<WorkItem, String> {
        unscripted("add_work_item")
    }

    fn update_work_item(
        &self,
        _: &StoredWorkQueue<'_>,
        _: UpdateWorkItemInput,
    ) -> Result<WorkItem, String> {
        unscripted("update_work_item")
    }

    /// Takes the item out of the stored queue.
    fn delete_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        node_id: &str,
    ) -> Result<DeletedNode, String> {
        let mut removed = None;
        home.store
            .update(home.project_id, home.queue_id, |queue| {
                if let Some(at) = queue.nodes.iter().position(|n| n.node_id == node_id) {
                    removed = Some(queue.nodes.remove(at));
                }
            })
            .map_err(|e| e.to_string())?;
        let node = removed.ok_or_else(|| format!("no item '{node_id}' to delete"))?;
        Ok(DeletedNode {
            node,
            reparented_children: Vec::new(),
            orphaned_branch: None,
            orphaned_session_id: None,
        })
    }

    /// Appends an item on the PR's head branch to the stored queue.
    fn adopt_pr_as_stack_node(
        &self,
        home: &StoredWorkQueue<'_>,
        facts: AdoptedPrFacts,
        parents: Vec<String>,
    ) -> Result<WorkItem, String> {
        let adopted = WorkItem {
            node_id: format!("adopted-{}", facts.pull_number),
            title: facts.title,
            branch: Some(facts.head_branch),
            parents,
            ..WorkItem::default()
        };
        home.store
            .update(home.project_id, home.queue_id, |queue| {
                queue.nodes.push(adopted.clone());
            })
            .map_err(|e| e.to_string())?;
        Ok(adopted)
    }

    fn adopt_pr_as_work_item(
        &self,
        _: &StoredWorkQueue<'_>,
        _: u64,
        _: Vec<String>,
        _: &dyn GithubPrInsightApi,
    ) -> Result<WorkItem, String> {
        unscripted("adopt_pr_as_work_item")
    }

    fn open_item_pr(
        &self,
        _: &StoredWorkQueue<'_>,
        _: &OpenPrInput<'_>,
        _: &dyn GithubPrApi,
    ) -> Result<AssignedPr, String> {
        unscripted("open_item_pr")
    }

    fn sync_node_to_github_pr(
        &self,
        _: &StoredWorkQueue<'_>,
        _: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &dyn GithubPrInsightApi,
    ) -> Result<u64, String> {
        unscripted("sync_node_to_github_pr")
    }

    fn move_work_item(
        &self,
        _: &SessionWorkQueue<'_>,
        _: &str,
        _: &str,
    ) -> Result<WorkQueue, String> {
        unscripted("move_work_item")
    }
}

impl QueueBranches for ScriptedEngine {
    fn merge_base(
        &self,
        _: &GitProgram,
        _: &Path,
        _: &str,
        _: &str,
    ) -> Result<String, WorkflowError> {
        unscripted("merge_base")
    }

    fn rebase_onto(
        &self,
        _: &GitProgram,
        _: &dyn GitPlumbing,
        _: &Path,
        _: &str,
        _: &str,
        _: &str,
    ) -> Result<(), WorkflowError> {
        unscripted("rebase_onto")
    }

    fn worktree_is_clean(&self, _: &GitProgram, _: &Path) -> Result<Vec<String>, WorkflowError> {
        unscripted("worktree_is_clean")
    }

    fn pull_base_into_node_branch(
        &self,
        _: &GitProgram,
        _: &dyn GitPlumbing,
        _: &SessionWorkQueue<'_>,
        _: &Path,
        _: &PullBaseRequest<'_>,
    ) -> Result<PullBaseReport, String> {
        unscripted("pull_base_into_node_branch")
    }

    fn repoint_work_item(
        &self,
        _: &GitProgram,
        _: &dyn GitPlumbing,
        _: &SessionWorkQueue<'_>,
        _: &Path,
        _: &RepointRequest<'_>,
        _: &dyn GithubPrApi,
    ) -> Result<WorkItem, String> {
        unscripted("repoint_work_item")
    }

    fn commit_flow(
        &self,
        _: &GitProgram,
        _: &Arc<dyn GitPlumbing>,
        _: &Path,
    ) -> Arc<dyn CommitFlowReads> {
        unscripted("commit_flow")
    }
}

#[async_trait]
impl QueueReads for ScriptedEngine {
    async fn pr_status_view_through_inbox(
        &self,
        _: &dyn GithubInboxReads,
        _: &RepoSlug,
        _: &str,
    ) -> PrStatusView {
        unscripted("pr_status_view_through_inbox")
    }

    async fn assemble_views_through_inbox(
        &self,
        _: &dyn Fs,
        _: &Path,
        _: &Path,
        _: &WorkQueue,
        _: &dyn GithubInboxReads,
        _: &RepoSlug,
    ) -> Result<Vec<NodeView>, WorkflowError> {
        unscripted("assemble_views_through_inbox")
    }

    /// A row per item, naming it and nothing else.
    async fn work_queue_status_view(
        &self,
        _: &dyn GithubInboxReads,
        _: &RepoSlug,
        queue: &WorkQueue,
    ) -> WorkQueueStatusView {
        WorkQueueStatusView {
            items: queue
                .nodes
                .iter()
                .map(|item| WorkItemStatus {
                    item_id: item.node_id.clone(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    async fn line_edges_through_inbox(
        &self,
        _: &dyn GithubInboxReads,
        _: &RepoSlug,
        _: &WorkQueue,
        _: &str,
    ) -> Vec<(String, LineEndpoint)> {
        unscripted("line_edges_through_inbox")
    }

    async fn queue_graph(
        &self,
        _: &dyn GithubInboxReads,
        _: &RepoSlug,
        _: &WorkQueue,
        _: &str,
    ) -> QueueGraph {
        unscripted("queue_graph")
    }

    async fn queue_chain_health(
        &self,
        _: ChainHealthSite<'_>,
        _: &WorkQueue,
        _: &[(String, LineEndpoint)],
    ) -> Vec<ItemChainHealth> {
        unscripted("queue_chain_health")
    }

    fn attach_to_rows(&self, _: &WorkQueue, _: Option<&QueueWaves>, _: &mut [WorkItemStatus]) {
        unscripted("attach_to_rows")
    }

    /// The pull request as the client describes it, with no reviews, checks or files.
    fn read_pr(
        &self,
        gh: &dyn GithubPrInsightApi,
        number: u64,
        _: bool,
    ) -> Result<PrReadView, WorkflowError> {
        let pr = gh.get_pr(number)?;
        Ok(PrReadView {
            number: pr.number,
            url: pr.url,
            title: pr.title,
            body: pr.body,
            state: pr.state,
            base_branch: pr.base_branch,
            head_branch: pr.head_branch,
            head_sha: pr.head_sha,
            mergeable: pr.mergeable,
            mergeable_state: pr.mergeable_state,
            additions: pr.additions,
            deletions: pr.deletions,
            changed_files: pr.changed_files,
            reviews: Vec::new(),
            checks: Vec::new(),
            files: None,
        })
    }

    fn read_pr_comments(
        &self,
        _: &dyn GithubPrInsightApi,
        _: u64,
    ) -> Result<PrCommentsView, WorkflowError> {
        unscripted("read_pr_comments")
    }

    fn search_repository_prs(
        &self,
        _: &dyn GithubPrInsightApi,
        _: &str,
        _: PrSearchInput,
    ) -> Result<Vec<PrSearchHit>, WorkflowError> {
        unscripted("search_repository_prs")
    }
}

#[async_trait]
impl QueueLanding for ScriptedEngine {
    async fn propagate(
        &self,
        _: &dyn QueueGit,
        _: &dyn QueueGithub,
        _: &PropagateRequest,
    ) -> Result<Propagated, EngineRefusal> {
        unscripted("propagate")
    }

    async fn land(
        &self,
        _: &dyn QueueGit,
        _: &dyn QueueGithub,
        _: &[LandItem],
        _: MergeMethod,
    ) -> LandReport {
        unscripted("land")
    }
}
