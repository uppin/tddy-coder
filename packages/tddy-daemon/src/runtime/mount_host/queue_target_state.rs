//! What reads the item state of the Coder-target sessions this daemon holds (`#queue-truth` 5/12):
//! the monitors the bus feeds, and the reconciler each one runs.

use std::sync::Arc;

use tddy_agent_launch::remote_hook_follower::{HookFeed, RemoteHookFollowers};
use tddy_session_lifecycle::queue_state_sync::{
    ChangesetItemResolver, FollowedFeeds, HookFeedProgress, LoggedFeedAnnouncer,
    QueueActivityPublisher, RemoteShellTargetFiles, SharedBus, TargetMonitors, TargetReconcilers,
};
use tddy_work_queue::api::state_sync::{SessionItemResolver, TargetReconcile};
use tddy_work_queue::state_sync::{StoreStateSync, TargetStateParts, TargetStateReconciler};

/// The bus subscriber that keeps a reconciler running for each target session `followers` reads.
pub(super) fn target_monitors(
    sessions_base_resolver: tddy_daemon_kernel::SessionsBaseResolver,
    bus: Arc<SharedBus>,
    followers: RemoteHookFollowers,
) -> TargetMonitors {
    let feeds: FollowedFeeds = Arc::new(move |session_id: &str| followers.hook_feed_of(session_id));
    TargetMonitors::new(feeds, target_reconcilers(sessions_base_resolver, bus))
}

/// The reconciler of one followed session: the queue's door over the session's OS user's sessions
/// directory, announcing on `bus`, and the item the session's changeset names there. `None` for a
/// user with no sessions base, and for a session of no item — its queue may be on another host,
/// which this daemon does not route to yet.
fn target_reconcilers(
    sessions_base_resolver: tddy_daemon_kernel::SessionsBaseResolver,
    bus: Arc<SharedBus>,
) -> TargetReconcilers {
    Arc::new(move |os_user: &str, session_id: &str, feed: &HookFeed| {
        let sessions_base = sessions_base_resolver(os_user)?;
        let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs::DiskFs);
        let item = ChangesetItemResolver::new(Arc::clone(&fs), sessions_base.clone())
            .item_of(session_id)?;
        let clock: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(tddy_daemon_kernel::now_unix_ms);
        let door = StoreStateSync::new(
            tddy_changeset_api::api::session_work_queue::SessionWorkQueues::with_fs(
                sessions_base.join("sessions"),
                fs,
            ),
            Arc::new(QueueActivityPublisher::new(Arc::clone(&bus), os_user)),
            Arc::clone(&clock),
        );
        let reconciler = TargetStateReconciler::new(TargetStateParts {
            session_id: session_id.to_string(),
            item,
            files: Arc::new(RemoteShellTargetFiles::new(feed)),
            follower: Arc::new(HookFeedProgress(feed.clone())),
            door: Arc::new(door),
            announcer: Arc::new(LoggedFeedAnnouncer),
            clock,
        });
        Some(Arc::new(reconciler) as Arc<dyn TargetReconcile>)
    })
}
