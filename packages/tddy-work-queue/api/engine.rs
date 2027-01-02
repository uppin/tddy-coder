//! The port to the queue's engine: everything the work queue does with a store, git, GitHub or the
//! inbox.
//!
//! The caller hands in git, its plumbing, the inbox and GitHub: they are resolved per call and per
//! token, so an engine made once could not hold them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_format::changeset::{AssignedPr, MergeMethod, WorkItem, WorkQueue};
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

use super::chain_health::ItemChainHealth;
use super::commit_flow::{CommitFlowError, InboxEntry, ItemCounts, OutboxEntry};
use super::items::{
    AddWorkItemInput, AdoptedPrFacts, DeletedNode, OpenPrInput, PullBaseReport, PullBaseRequest,
    RepointRequest, SessionWorkQueue, StoredWorkQueue, UpdateWorkItemInput,
};
use super::landing::{
    EngineRefusal, LandItem, LandReport, PropagateRequest, Propagated, QueueGit, QueueGithub,
};
use super::pull_requests::{PrCommentsView, PrReadView, PrSearchInput};

/// The queue an item is added to: a session's own, or a record of the project's store.
pub enum QueueHome<'a> {
    Session(SessionWorkQueue<'a>),
    Stored(StoredWorkQueue<'a>),
}

/// Edits of a queue's items, each one write of its store.
pub trait QueueItems: Send + Sync {
    fn add_work_item(
        &self,
        home: QueueHome<'_>,
        input: AddWorkItemInput,
    ) -> Result<WorkItem, String>;
    fn update_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        input: UpdateWorkItemInput,
    ) -> Result<WorkItem, String>;
    fn delete_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        node_id: &str,
    ) -> Result<DeletedNode, String>;
    fn adopt_pr_as_stack_node(
        &self,
        home: &StoredWorkQueue<'_>,
        facts: AdoptedPrFacts,
        parents: Vec<String>,
    ) -> Result<WorkItem, String>;
    fn adopt_pr_as_work_item(
        &self,
        home: &StoredWorkQueue<'_>,
        pull_number: u64,
        parents: Vec<String>,
        gh: &dyn GithubPrInsightApi,
    ) -> Result<WorkItem, String>;
    /// Open `input.item_id`'s pull request as the project's account and assign it to the item
    /// (`#queue-truth` 3/12). Refused before GitHub is called when the item has a PR or no branch.
    fn open_item_pr(
        &self,
        home: &StoredWorkQueue<'_>,
        input: &OpenPrInput<'_>,
        gh: &dyn GithubPrApi,
    ) -> Result<AssignedPr, String>;
    fn sync_node_to_github_pr(
        &self,
        home: &StoredWorkQueue<'_>,
        node_id: &str,
        title: Option<&str>,
        body: Option<&str>,
        gh: &dyn GithubPrInsightApi,
    ) -> Result<u64, String>;
    fn move_work_item(
        &self,
        session: &SessionWorkQueue<'_>,
        node_id: &str,
        direction: &str,
    ) -> Result<WorkQueue, String>;
}

/// Git work on the branches of a queue.
pub trait QueueBranches: Send + Sync {
    fn merge_base(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        a: &str,
        b: &str,
    ) -> Result<String, WorkflowError>;
    fn rebase_onto(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        new_base: &str,
        old_base: &str,
        branch: &str,
    ) -> Result<(), WorkflowError>;
    fn worktree_is_clean(&self, git: &GitProgram, dir: &Path)
        -> Result<Vec<String>, WorkflowError>;
    fn pull_base_into_node_branch(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        session: &SessionWorkQueue<'_>,
        repo_root: &Path,
        request: &PullBaseRequest<'_>,
    ) -> Result<PullBaseReport, String>;
    fn repoint_work_item(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        session: &SessionWorkQueue<'_>,
        repo_root: &Path,
        request: &RepointRequest<'_>,
        gh: &dyn GithubPrApi,
    ) -> Result<WorkItem, String>;
    /// The commit flow of the clone at `repo_dir`: one per clone, its cache shared by every reader.
    fn commit_flow(
        &self,
        git: &GitProgram,
        plumbing: &Arc<dyn GitPlumbing>,
        repo_dir: &Path,
    ) -> Arc<dyn CommitFlowReads>;
}

/// The commit flow read from one clone.
pub trait CommitFlowReads: Send + Sync {
    /// Refreshes the clone's remote-tracking refs.
    fn fetch(&self) -> Result<(), CommitFlowError>;
    fn inbox(
        &self,
        queue: &[ItemBranch],
        item_id: &str,
    ) -> Result<Vec<InboxEntry>, CommitFlowError>;
    fn outbox(
        &self,
        queue: &[ItemBranch],
        item_id: &str,
    ) -> Result<Vec<OutboxEntry>, CommitFlowError>;
    fn counts(&self, queue: &[ItemBranch]) -> Result<Vec<ItemCounts>, CommitFlowError>;
}

/// Where the chain health of a queue is read.
pub struct ChainHealthSite<'a> {
    pub git: &'a GitProgram,
    pub plumbing: &'a Arc<dyn GitPlumbing>,
    pub inbox: &'a dyn GithubInboxReads,
    pub repo: &'a RepoSlug,
    pub repo_root: Option<PathBuf>,
}

/// What GitHub says about a queue, through the inbox or a client.
#[async_trait]
pub trait QueueReads: Send + Sync {
    async fn pr_status_view_through_inbox(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        branch: &str,
    ) -> PrStatusView;
    async fn assemble_views_through_inbox(
        &self,
        fs: &dyn Fs,
        parent_dir: &Path,
        sessions_root: &Path,
        queue: &WorkQueue,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
    ) -> Result<Vec<NodeView>, WorkflowError>;
    async fn work_queue_status_view(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
    ) -> WorkQueueStatusView;
    async fn line_edges_through_inbox(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
        trunk: &str,
    ) -> Vec<(String, LineEndpoint)>;
    async fn queue_graph(
        &self,
        inbox: &dyn GithubInboxReads,
        repo: &RepoSlug,
        queue: &WorkQueue,
        trunk: &str,
    ) -> QueueGraph;
    async fn queue_chain_health(
        &self,
        site: ChainHealthSite<'_>,
        queue: &WorkQueue,
        line: &[(String, LineEndpoint)],
    ) -> Vec<ItemChainHealth>;
    /// Folds each group's roll-up into its row.
    fn attach_to_rows(
        &self,
        queue: &WorkQueue,
        derived: Option<&QueueWaves>,
        rows: &mut [WorkItemStatus],
    );
    fn read_pr(
        &self,
        gh: &dyn GithubPrInsightApi,
        number: u64,
        include_files: bool,
    ) -> Result<PrReadView, WorkflowError>;
    fn read_pr_comments(
        &self,
        gh: &dyn GithubPrInsightApi,
        number: u64,
    ) -> Result<PrCommentsView, WorkflowError>;
    fn search_repository_prs(
        &self,
        gh: &dyn GithubPrInsightApi,
        repo: &str,
        input: PrSearchInput,
    ) -> Result<Vec<PrSearchHit>, WorkflowError>;
}

/// Landing and propagating, over the git and GitHub the caller hands in.
#[async_trait]
pub trait QueueLanding: Send + Sync {
    async fn propagate(
        &self,
        git: &dyn QueueGit,
        gh: &dyn QueueGithub,
        request: &PropagateRequest,
    ) -> Result<Propagated, EngineRefusal>;
    /// Land `line`, every item merged by `method` (`#queue-truth` 2/12).
    async fn land(
        &self,
        git: &dyn QueueGit,
        gh: &dyn QueueGithub,
        line: &[LandItem],
        method: MergeMethod,
    ) -> LandReport;
}

/// All of it, as one injection.
pub trait WorkQueueEngine: QueueItems + QueueBranches + QueueReads + QueueLanding {}

impl<T: QueueItems + QueueBranches + QueueReads + QueueLanding> WorkQueueEngine for T {}
