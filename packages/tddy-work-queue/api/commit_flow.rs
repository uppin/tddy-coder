//! The values of a work item's commit flow (`#workqueue` 11/14): its inbox and its outbox.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowCommit {
    pub sha: String,
    pub subject: String,
}

/// Where an inbox commit comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitSource {
    /// The nearest line ancestor item whose branch carries it.
    Item(String),
    Trunk(String),
    External(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prediction {
    Clean,
    /// The files it would conflict in.
    Conflicts(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxEntry {
    pub commit: FlowCommit,
    pub source: CommitSource,
    pub prediction: Prediction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxEntry {
    pub successor: String,
    pub commit: FlowCommit,
}

/// One item's counts for its queue row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemCounts {
    pub item_id: String,
    pub inbox: usize,
    pub outbox: usize,
    /// Inbox commits predicted to conflict.
    pub conflicts: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFlowError(pub String);

impl std::fmt::Display for CommitFlowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CommitFlowError {}
