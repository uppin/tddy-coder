//! What landing and propagating take and answer (`#workqueue` 14/14), and the git and GitHub ports
//! they act through.

use async_trait::async_trait;

/// A local branch's relation to its remote, for the propagation gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalBranchState {
    InSync,
    Dirty,
    Unpushed,
    Unpulled,
    Diverged,
    Unpublished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError(pub String);

/// The git operations the engines need, in the item's own worktree.
#[async_trait]
pub trait QueueGit: Send + Sync {
    async fn fetch(&self) -> Result<(), EngineError>;
    async fn local_branch_state(&self, branch: &str) -> Result<LocalBranchState, EngineError>;
    /// Commits on `origin/<onto>` that `origin/<branch>` lacks.
    async fn inbox_count(&self, branch: &str, onto: &str) -> Result<u32, EngineError>;
    /// Files a rebase of `branch` onto `onto` would conflict in (empty: clean).
    async fn predicted_conflicts(
        &self,
        branch: &str,
        onto: &str,
    ) -> Result<Vec<String>, EngineError>;
    async fn tip(&self, branch: &str) -> Result<String, EngineError>;
    async fn rebase_onto(&self, branch: &str, onto: &str) -> Result<(), EngineError>;
    async fn push_with_lease(&self, branch: &str, expected_sha: &str) -> Result<(), EngineError>;
}

/// The GitHub operations the engines need.
#[async_trait]
pub trait QueueGithub: Send + Sync {
    /// Merge PR `number` with a merge commit; answers the merge commit's SHA.
    async fn merge(&self, number: u64) -> Result<String, EngineError>;
    /// Merge PR `number` by `method` (`#queue-truth` 2/12); answers the resulting commit's SHA. A
    /// world that cannot choose the method refuses rather than merging another way.
    async fn merge_with(
        &self,
        number: u64,
        method: tddy_changeset_format::changeset::MergeMethod,
    ) -> Result<String, EngineError> {
        Err(EngineError(format!(
            "cannot merge #{number} by {}: this GitHub port does not choose a merge method",
            method.as_github()
        )))
    }
    async fn retarget(&self, number: u64, base: &str) -> Result<(), EngineError>;
}

/// Why an engine did not act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineRefusal {
    /// The item's local branch is not clean, pushed and level; `actions` fix it, in order
    /// (`commit`, `pull`, `push`).
    LocalBranch {
        state: LocalBranchState,
        actions: Vec<&'static str>,
    },
    /// A pre-flight condition does not hold.
    Preflight {
        condition: &'static str,
        detail: String,
    },
    /// Git or GitHub failed.
    Failed(String),
}

/// One item to propagate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropagateRequest {
    pub item_id: String,
    pub branch: String,
    /// The line parent's branch (or the trunk) to rebase onto.
    pub onto: String,
    pub pr_number: Option<u64>,
    /// `Some(base)` when the PR's base must change to the new line parent.
    pub retarget_to: Option<String>,
    /// Whether the base's CI is green (the propagation `checks` condition).
    pub base_checks_green: bool,
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Propagated {
    pub item_id: String,
    pub onto: String,
    pub commits_taken: u32,
}

impl From<EngineError> for EngineRefusal {
    fn from(error: EngineError) -> Self {
        EngineRefusal::Failed(error.0)
    }
}

impl std::fmt::Display for EngineRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineRefusal::LocalBranch { state, actions } => write!(
                f,
                "local branch is {state:?}; {} first",
                actions.join(", then ")
            ),
            EngineRefusal::Preflight { condition, detail } => write!(f, "{condition}: {detail}"),
            EngineRefusal::Failed(why) => write!(f, "{why}"),
        }
    }
}

/// One item of the line to land, with its merge conditions already evaluated (n13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandItem {
    pub item_id: String,
    pub branch: String,
    pub pr_number: u64,
    /// `None` when every merge condition is met; else the condition holding it up and its detail.
    pub held_up_on: Option<(String, String)>,
    /// What sits directly on this item, to propagate after it merges (onto the trunk).
    pub successors: Vec<PropagateRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LandReport {
    /// `(item_id, merge sha)` in landing order.
    pub landed: Vec<(String, String)>,
    pub propagated: Vec<Propagated>,
    /// The first item that could not land and why.
    pub stopped_at: Option<(String, String)>,
}
