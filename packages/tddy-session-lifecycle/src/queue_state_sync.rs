//! The session notification bus feeding the queue's own state (`#queue-truth` 1/12): what turns a
//! session's notifications into its item's `session.lifecycle` signal, and each change of an item's
//! signals into a `work_queue` notification on the queue owner's session.
//!
//! - [`SessionLifecycleSubscriber`] is the bus subscriber: it maps a session's own notification to a
//!   [`SessionLifecycle`](tddy_work_queue_rules::item_signals::SessionLifecycle) ([`lifecycle_of`])
//!   and records it through the
//!   [`SessionLifecycleRecorder`](tddy_work_queue_api::api::state_sync::SessionLifecycleRecorder)
//!   of the session's OS user.
//! - [`QueueActivityPublisher`] is the door's
//!   [`QueueActivitySink`](tddy_work_queue_api::api::state_sync::QueueActivitySink): it raises each
//!   change on the bus, as an activity of the owner session.
//! - [`ChangesetItemResolver`] finds a session's item: the session's changeset names its
//!   orchestrator, whose queue lists the item.
//! - [`TargetMonitors`] is the second bus subscriber (`#queue-truth` 5/12): it keeps one
//!   [`TargetReconcile`](tddy_work_queue_api::api::state_sync::TargetReconcile) running per followed
//!   Coder-target session, which reads the target's item-state file and the follower's progress
//!   through [`RemoteShellTargetFiles`] and [`HookFeedProgress`]. No daemon runs on a target, so
//!   the daemon holding the session reads it. The follower's own stalls — stalled, unreachable,
//!   resumed — stay `fix/remote-session-events-relay`'s; this adds the item's `session.events`
//!   signal and a measure of the follower that needs no stream to end.
//!
//! - [`QueueTrunkSubscriber`] is the third (`#queue-truth` 12/12): a commit landing on the trunk an
//!   orchestrator watches reads that orchestrator's queue trunk again.
//!
//! Queues live in one OS user's sessions directory, so the composition root builds the recorder
//! (the queue's door, this sink and this resolver) per OS user ([`LifecycleRecorders`]). A session
//! whose queue is on another host is not routable here: its item is not found and nothing is
//! recorded.

mod lifecycle_of;
mod publisher;
mod resolver;
mod subscriber;
mod target_feed_notice;
mod target_files;
mod target_monitors;
mod trunk_subscriber;

pub use lifecycle_of::lifecycle_of;
pub use publisher::{QueueActivityPublisher, RouteNoticePublisher, SharedBus};
pub use resolver::ChangesetItemResolver;
pub use subscriber::{LifecycleRecorders, SessionLifecycleSubscriber};
pub use target_feed_notice::LoggedFeedAnnouncer;
pub use target_files::{HookFeedProgress, RemoteShellTargetFiles, READ_DEADLINE};
pub use target_monitors::{FollowedFeeds, TargetMonitors, TargetReconcilers, RECONCILE_EVERY};
pub use trunk_subscriber::QueueTrunkSubscriber;
