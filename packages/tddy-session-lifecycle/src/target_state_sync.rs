//! What reads a Coder-target session's item state for its queue (`#queue-truth` 5/12).
//!
//! No daemon runs on a target, so the daemon that holds the session reads it: [`files`] gives the
//! work queue's `TargetFiles` and `FollowerProgress` ports over the session's remote shell and its
//! hook-log follower, and [`monitors`] runs one reconciler per followed session — on every 15 s
//! and on every notification the session raises, so a line the follower delivered is read at once.
//!
//! The follower itself is not edited and its own states — stalled, unreachable, resumed — are
//! `fix/remote-session-events-relay`'s. What this adds to them is the item's `session.events`
//! signal, and a second measure of the follower that needs no stream to end: the bytes it has
//! delivered against the log's size.

pub mod files;
pub mod monitors;

pub use files::{HookFeedProgress, RemoteShellTargetFiles, READ_DEADLINE};
pub use monitors::{FollowedFeeds, TargetMonitors, TargetReconcilers, RECONCILE_EVERY};
