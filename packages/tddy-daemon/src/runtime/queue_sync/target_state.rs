//! What reads the item state of the Coder-target sessions this daemon holds (`#queue-truth` 5/12):
//! the monitors the bus feeds, and the reconciler each one runs — written through the same routing
//! door as the lifecycle, so a queue on another daemon is reached the same way.

use std::sync::Arc;

use tddy_agent_launch::remote_hook_follower::{HookFeed, RemoteHookFollowers};
use tddy_session_lifecycle::queue_state_sync::{
    ChangesetItemResolver, FollowedFeeds, HookFeedProgress, LoggedFeedAnnouncer,
    RemoteShellTargetFiles, TargetMonitors, TargetReconcilers,
};
use tddy_work_queue::api::state_sync::{RoutedItemResolver, TargetReconcile};
use tddy_work_queue::state_sync::{RoutedItemDoor, TargetStateParts, TargetStateReconciler};

use super::QueueSyncHost;

impl QueueSyncHost {
    /// The bus subscriber that keeps a reconciler running for each target session `followers`
    /// reads.
    pub(in crate::runtime) fn target_monitors(
        self: &Arc<Self>,
        followers: RemoteHookFollowers,
    ) -> TargetMonitors {
        let feeds: FollowedFeeds =
            Arc::new(move |session_id: &str| followers.hook_feed_of(session_id));
        let host = Arc::clone(self);
        let reconcilers: TargetReconcilers =
            Arc::new(move |os_user: &str, session_id: &str, feed: &HookFeed| {
                host.target_reconciler(os_user, session_id, feed)
            });
        TargetMonitors::new(feeds, reconcilers)
    }

    /// The reconciler of one followed session: the routing door over the session's OS user's
    /// queues, and the item the session's changeset names, wherever its queue is held. `None` for
    /// a user with no routing door yet and for a session of no item.
    fn target_reconciler(
        &self,
        os_user: &str,
        session_id: &str,
        feed: &HookFeed,
    ) -> Option<Arc<dyn TargetReconcile>> {
        let routed = self.routed_for(os_user)?;
        let sessions_base = (self.sessions_base_resolver)(os_user)?;
        let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs::DiskFs);
        let item = ChangesetItemResolver::new(fs, sessions_base).routed_item_of(session_id)?;
        let reconciler = TargetStateReconciler::new(TargetStateParts {
            session_id: session_id.to_string(),
            item: item.item,
            files: Arc::new(RemoteShellTargetFiles::new(feed)),
            follower: Arc::new(HookFeedProgress(feed.clone())),
            door: Arc::new(RoutedItemDoor::new(routed, item.queue_daemon_instance_id)),
            announcer: Arc::new(LoggedFeedAnnouncer),
            clock: Arc::new(tddy_daemon_kernel::now_unix_ms),
        });
        Some(Arc::new(reconciler))
    }
}
