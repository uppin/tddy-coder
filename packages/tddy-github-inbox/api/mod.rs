//! The inbox's value types and the port a reader of the inbox takes.

mod feed;
mod reads;
mod values;

pub use feed::{GithubInboxFeed, RepoReaders, StepReport};
pub use reads::{GithubInboxReads, StackWatchGuard};
pub use tddy_github_api::api::trunk_feed::RepoSlug;
pub use values::{
    Cached, EventKind, InboxError, InboxEvent, InboxSubscription, PrCommit, PrConversation, RowKey,
};
