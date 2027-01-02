//! The work queue's engine as the port callers are handed
//! ([`crate::api::engine::WorkQueueEngine`]): each method is one call of this crate's function.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::{AssignedPr, WorkItem, WorkQueue};
use tddy_fs_contract::Fs;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;
use tddy_github_api::api::pr_api::{GithubPrApi, GithubPrInsightApi, PrSearchHit};
use tddy_github_inbox_api::api::{GithubInboxReads, RepoSlug};
use tddy_service_interface::proto::work_queue::{
    PrStatusView, WorkItemStatus, WorkQueueStatusView,
};
use tddy_session_store_api::api::error::WorkflowError;
use tddy_work_queue_rules::line_branches::ItemBranch;
use tddy_work_queue_rules::lineage::{LineEndpoint, QueueGraph};
use tddy_work_queue_rules::node_views::NodeView;
use tddy_work_queue_rules::waves::QueueWaves;

use tddy_changeset_api::api::changeset::MergeMethod;

use crate::api::chain_health::ItemChainHealth;
use crate::api::commit_flow::{CommitFlowError, InboxEntry, ItemCounts, OutboxEntry};
use crate::api::engine::{
    ChainHealthSite, CommitFlowReads, QueueBranches, QueueHome, QueueItems, QueueLanding,
    QueueReads,
};
use crate::api::items::{
    AddWorkItemInput, AdoptedPrFacts, DeletedNode, OpenPrInput, PullBaseReport, PullBaseRequest,
    RepointRequest, SessionWorkQueue, StoredWorkQueue, UpdateWorkItemInput,
};
use crate::api::landing::{
    EngineRefusal, LandItem, LandReport, PropagateRequest, Propagated, QueueGit, QueueGithub,
};
use crate::api::pull_requests::{PrCommentsView, PrReadView, PrSearchInput};
use crate::commit_flow::CommitFlow;
use crate::{
    chain_health_reads, commit_flow, engine, git_ops, group_rollup, inbox_reads, item_ops, lineage,
    pr_insight,
};

/// The engine that runs in this process, over the stores and the programs its callers hand in.
pub struct LocalWorkQueueEngine;

impl QueueItems for LocalWorkQueueEngine {
    fn add_work_item(
        &self,
        home: QueueHome<'_>,
        input: AddWorkItemInput,
    ) -> Result<WorkItem, String> {
        match home {
            QueueHome::Session(session) => item_ops::add_work_item(&session, input),
            QueueHome::Stored(stored) => item_ops::add_work_item(&stored, input),
        }
    }

    fn update_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        input: UpdateWorkItemInput,
    ) -> Result<WorkItem, String> {
        item_ops::update_work_item(home, input)
    }

    fn delete_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        node_id: &str,
    ) -> Result<DeletedNode, String> {
        item_ops::delete_work_item(home, node_id)
    }

    fn adopt_pr_as_stack_node(
        &self,
        home: &StoredWorkQueue<'_>,
        facts: AdoptedPrFacts,
        parents: Vec<String>,
    ) -> Result<WorkItem, String> {
        item_ops::adopt_pr_as_stack_node(home, facts, parents)
    }

    fn adopt_pr_as_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        pull_number: u64,
        parents: Vec<String>,
        gh: &dyn GithubPrInsightApi,
    ) -> Result<WorkItem, String> {
        item_ops::adopt_pr_as_work_item(home, pull_number, parents, gh)
    }

    fn open_item_pr(
        &self,
        home: &StoredWorkQueue<'_>,
        input: &OpenPrInput<'_>,
        gh: &dyn GithubPrApi,
    ) -> Result<AssignedPr, String> {
        item_ops::open_pr::open_item_pr(home, input, gh)
    }

    fn sync_node_to_github_pr(
        &self,
        home: &StoredWorkQueue<'_>,
        node_id: &str,
        title: Option<&str>,
        body: Option<&str>,
        gh: &dyn GithubPrInsightApi,
    ) -> Result<u64, String> {
        item_ops::sync_node_to_github_pr(home, node_id, title, body, gh)
    }

    fn move_work_item(
        &self,
        session: &SessionWorkQueue<'_>,
        node_id: &str,
        direction: &str,
    ) -> Result<WorkQueue, String> {
        item_ops::move_work_item(session, node_id, direction)
    }
}

impl QueueBranches for LocalWorkQueueEngine {
    fn merge_base(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        a: &str,
        b: &str,
    ) -> Result<String, WorkflowError> {
        git_ops::merge_base(git, repo_root, a, b)
    }

    fn rebase_onto(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        new_base: &str,
        old_base: &str,
        branch: &str,
    ) -> Result<(), WorkflowError> {
        git_ops::rebase_onto(git, plumbing, repo_root, new_base, old_base, branch)
    }

    fn worktree_is_clean(
        &self,
        git: &GitProgram,
        dir: &Path,
    ) -> Result<Vec<String>, WorkflowError> {
        git_ops::worktree_is_clean(git, dir)
    }

    fn pull_base_into_node_branch(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        session: &SessionWorkQueue<'_>,
        repo_root: &Path,
        request: &PullBaseRequest<'_>,
    ) -> Result<PullBaseReport, String> {
        item_ops::pull_base_into_node_branch(git, plumbing, session, repo_root, request)
    }

    fn repoint_work_item(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        session: &SessionWorkQueue<'_>,
        repo_root: &Path,
        request: &RepointRequest<'_>,
        gh: &dyn GithubPrApi,
    ) -> Result<WorkItem, String> {
        item_ops::repoint_work_item(git, plumbing, session, repo_root, request, gh)
    }

    fn commit_flow(
        &self,
        git: &GitProgram,
        plumbing: &Arc<dyn GitPlumbing>,
        repo_dir: &Path,
    ) -> Arc<dyn CommitFlowReads> {
        commit_flow::shared_for(git, plumbing, repo_dir)
    }
}

impl CommitFlowReads for CommitFlow {
    fn fetch(&self) -> Result<(), CommitFlowError> {
        CommitFlow::fetch(self)
    }

    fn inbox(
        &self,
        queue: &[ItemBranch],
        item_id: &str,
    ) -> Result<Vec<InboxEntry>, CommitFlowError> {
        CommitFlow::inbox(self, queue, item_id)
    }

    fn outbox(
        &self,
        queue: &[ItemBranch],
        item_id: &str,
    ) -> Result<Vec<OutboxEntry>, CommitFlowError> {
        CommitFlow::outbox(self, queue, item_id)
    }

    fn counts(&self, queue: &[ItemBranch]) -> Result<Vec<ItemCounts>, CommitFlowError> {
        CommitFlow::counts(self, queue)
    }
}

#[async_trait]
impl QueueReads for LocalWorkQueueEngine {
    async fn pr_status_view_through_inbox(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        branch: &str,
    ) -> PrStatusView {
        inbox_reads::pr_status_view_through_inbox(inbox, repo, branch).await
    }

    async fn assemble_views_through_inbox(
        &self,
        fs: &dyn Fs,
        parent_dir: &Path,
        sessions_root: &Path,
        queue: &WorkQueue,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
    ) -> Result<Vec<NodeView>, WorkflowError> {
        inbox_reads::assemble_views_through_inbox(fs, parent_dir, sessions_root, queue, inbox, repo)
            .await
    }

    async fn work_queue_status_view(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
    ) -> WorkQueueStatusView {
        inbox_reads::work_queue_status_view(inbox, repo, queue).await
    }

    async fn line_edges_through_inbox(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
        trunk: &str,
    ) -> Vec<(String, LineEndpoint)> {
        lineage::line_edges_through_inbox(inbox, repo, queue, trunk).await
    }

    async fn queue_graph(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
        trunk: &str,
    ) -> QueueGraph {
        lineage::queue_graph(inbox, repo, queue, trunk).await
    }

    async fn queue_chain_health(
        &self,
        site: ChainHealthSite<'_>,
        queue: &WorkQueue,
        line: &[(String, LineEndpoint)],
    ) -> Vec<ItemChainHealth> {
        chain_health_reads::queue_chain_health(
            site.git,
            site.plumbing,
            site.inbox,
            site.repo,
            queue,
            line,
            site.repo_root,
        )
        .await
    }

    fn attach_to_rows(
        &self,
        queue: &WorkQueue,
        derived: Option<&QueueWaves>,
        rows: &mut [WorkItemStatus],
    ) {
        group_rollup::attach_to_rows(queue, derived, rows);
    }

    fn read_pr(
        &self,
        gh: &dyn GithubPrInsightApi,
        number: u64,
        include_files: bool,
    ) -> Result<PrReadView, WorkflowError> {
        pr_insight::read_pr(gh, number, include_files)
    }

    fn read_pr_comments(
        &self,
        gh: &dyn GithubPrInsightApi,
        number: u64,
    ) -> Result<PrCommentsView, WorkflowError> {
        pr_insight::read_pr_comments(gh, number)
    }

    fn search_repository_prs(
        &self,
        gh: &dyn GithubPrInsightApi,
        repo: &str,
        input: PrSearchInput,
    ) -> Result<Vec<PrSearchHit>, WorkflowError> {
        pr_insight::search_repository_prs(gh, repo, input)
    }
}

#[async_trait]
impl QueueLanding for LocalWorkQueueEngine {
    async fn propagate(
        &self,
        git: &dyn QueueGit,
        gh: &dyn QueueGithub,
        request: &PropagateRequest,
    ) -> Result<Propagated, EngineRefusal> {
        engine::propagate(git, gh, request).await
    }

    async fn land(
        &self,
        git: &dyn QueueGit,
        gh: &dyn QueueGithub,
        line: &[LandItem],
        method: MergeMethod,
    ) -> LandReport {
        engine::land_with(git, gh, line, method).await
    }
}
