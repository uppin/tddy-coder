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
//!
//! Queues live in one OS user's sessions directory, so the composition root builds the recorder
//! (the queue's door, this sink and this resolver) per OS user ([`LifecycleRecorders`]). A session
//! whose queue is on another host is not routable here: its item is not found and nothing is
//! recorded.

mod lifecycle_of;
mod publisher;
mod resolver;
mod subscriber;

pub use lifecycle_of::lifecycle_of;
pub use publisher::{QueueActivityPublisher, RouteNoticePublisher, SharedBus};
pub use resolver::ChangesetItemResolver;
pub use subscriber::{LifecycleRecorders, SessionLifecycleSubscriber};
