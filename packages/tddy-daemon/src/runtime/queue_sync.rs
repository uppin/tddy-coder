//! The queue's item state on this daemon (`#queue-truth` 1/12 and 4/12): what records a session's
//! lifecycle on its work item wherever the queue is held, and what takes the item state another
//! daemon sends for a queue held here.
//!
//! A queue lives in one OS user's sessions directory, so the door, its outbox and its delivery loop
//! are built per OS user, the first time one of that user's sessions is heard of, and kept.
//!
//! - A session whose orchestrator is on this daemon is recorded through the user's own door.
//! - One whose orchestrator is on another daemon is written to the user's outbox
//!   (`<sessions base>/queue-sync-outbox.json`) and delivered by a direct call to that daemon,
//!   retried with backoff until it answers, never dropped; a route failing past the window is
//!   announced on the session bus.
//! - A batch another daemon sends here is applied through [`RemoteSignalsApplier`], once per
//!   (origin, sequence).

mod holds;
mod target_state;
mod trunk;
mod worktrees;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::QueueChange;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_daemon_kernel::SessionsBaseResolver;
use tddy_fs_contract::Fs;
use tddy_session_lifecycle::queue_state_sync::{
    ChangesetItemResolver, LifecycleRecorders, QueueActivityPublisher, RouteNoticePublisher,
    SharedBus,
};
use tddy_work_queue::api::state_sync::{
    HoldsRefresh, QueueDoors, QueueHostRoutes, QueueStateSync, RemoteItemSignals,
    RemoteSignalsApplier, SessionItemResolver, SessionLifecycleRecorder, StateSyncError,
};
use tddy_work_queue::state_sync::{
    retry_delay, HoldsRefreshedAfterLifecycle, RemoteSignalsService, RoutedDoors,
    RoutedLifecycleSync, RoutedStateSync, SessionKeyedDoor, StoreStateSync, SyncOutbox,
    WorktreeRefreshedAfterLifecycle,
};

/// The outbox file, in an OS user's sessions base.
const OUTBOX_FILE: &str = "queue-sync-outbox.json";

/// The composition of the queue's item state on this daemon.
pub(super) struct QueueSyncHost {
    sessions_base_resolver: SessionsBaseResolver,
    bus: Arc<SharedBus>,
    /// This daemon by the id that survives its restarts: what the batches it sends are sent as.
    origin_instance_id: String,
    /// The calls to the daemons that hold queues; set once the RPC handlers exist.
    routes: OnceLock<Arc<dyn QueueHostRoutes>>,
    /// The routing door of each OS user's queues, built the first time one is asked for and kept:
    /// one outbox and one delivery loop per user, however many sources write through it.
    routed: Mutex<HashMap<String, Arc<RoutedStateSync>>>,
    /// The services applying what other daemons send, per OS user, each keeping what it applied.
    remote: Mutex<HashMap<String, Arc<RemoteSignalsService>>>,
    /// What holds a ready item back: the roster the facts come from and the queues evaluated.
    holds: holds::HoldsState,
    /// What the items' worktrees are read with, and which sessions live.
    worktrees: worktrees::WorktreesState,
    /// What a queue's trunk is read with, and which queues have had theirs read.
    trunk: trunk::TrunkHooks,
}

impl QueueSyncHost {
    pub(super) fn new(
        sessions_base_resolver: SessionsBaseResolver,
        bus: Arc<SharedBus>,
        origin_instance_id: String,
    ) -> Arc<Self> {
        Arc::new(Self {
            sessions_base_resolver,
            bus,
            origin_instance_id,
            routes: OnceLock::new(),
            routed: Mutex::new(HashMap::new()),
            remote: Mutex::new(HashMap::new()),
            holds: holds::HoldsState::default(),
            worktrees: worktrees::WorktreesState::default(),
            trunk: trunk::TrunkHooks::default(),
        })
    }

    /// Call the daemons that hold queues through `routes` from now on. Until then no recorder is
    /// built, and a session's lifecycle is heard of again on its next change.
    pub(super) fn attach_routes(&self, routes: Arc<dyn QueueHostRoutes>) {
        if self.routes.set(routes).is_err() {
            log::error!("the queue host routes were attached twice; keeping the first");
        }
    }

    /// What the lifecycle subscriber asks for a recorder per OS user.
    pub(super) fn recorders(self: &Arc<Self>) -> LifecycleRecorders {
        let host = Arc::clone(self);
        Arc::new(move |os_user: &str| host.recorder_for(os_user))
    }

    /// The recorder of `os_user`'s sessions: the lifecycle goes to its item, then the holds of the
    /// item's queue are evaluated again (a running session fills a lane, an ended one frees it).
    fn recorder_for(self: &Arc<Self>, os_user: &str) -> Option<Arc<dyn SessionLifecycleRecorder>> {
        let routed = self.routed_for(os_user)?;
        let sessions_base = (self.sessions_base_resolver)(os_user)?;
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let items = Arc::new(ChangesetItemResolver::new(fs, sessions_base));
        let recorder = Arc::new(RoutedLifecycleSync::new(routed, items.clone()));
        let recorder = Arc::new(HoldsRefreshedAfterLifecycle::new(
            recorder,
            items as Arc<dyn SessionItemResolver>,
            Arc::clone(self) as Arc<dyn HoldsRefresh>,
            os_user,
        ));
        // A session that starts living or ends changes whether its worktree is in use
        // (`#queue-truth` 10/12).
        Some(Arc::new(WorktreeRefreshedAfterLifecycle::new(
            recorder,
            Arc::clone(&self.worktrees.alive),
            self.worktree_refresh_for(os_user),
        )))
    }

    /// Read the holds' facts from `roster` from now on; see [`holds`].
    pub(super) fn attach_roster(
        self: &Arc<Self>,
        roster: Arc<tddy_host_roster::HostRoster>,
        config: Arc<tddy_daemon_kernel::config::DaemonConfig>,
    ) {
        self.attach_holds_roster(roster, config);
    }

    /// `os_user`'s routing door: the local door for a queue held here, the outbox and the direct
    /// call for one held by another daemon. `None` until the routes are attached, or for a user
    /// with no sessions base or no openable outbox.
    fn routed_for(&self, os_user: &str) -> Option<Arc<RoutedStateSync>> {
        let mut doors = self.routed.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(routed) = doors.get(os_user) {
            return Some(Arc::clone(routed));
        }
        let sessions_base = (self.sessions_base_resolver)(os_user)?;
        let route = self.routes.get()?.route_for(os_user)?;
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let outbox = SyncOutbox::open(Arc::clone(&fs), sessions_base.join(OUTBOX_FILE))
            .map_err(|e| log::error!("the queue sync outbox of {os_user} did not open: {e}"))
            .ok()?;
        let routed = Arc::new(RoutedStateSync::new(
            Arc::new(self.store_door(os_user, &sessions_base, &fs)),
            route,
            outbox,
            Arc::new(RouteNoticePublisher::new(Arc::clone(&self.bus), os_user)),
            self.origin_instance_id.clone(),
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        ));
        spawn_delivery(Arc::clone(&routed), os_user.to_string());
        doors.insert(os_user.to_string(), Arc::clone(&routed));
        Some(routed)
    }

    /// The door over `os_user`'s queues, announcing each change on the bus.
    fn store_door(
        &self,
        os_user: &str,
        sessions_base: &std::path::Path,
        fs: &Arc<dyn Fs>,
    ) -> StoreStateSync {
        StoreStateSync::new(
            SessionWorkQueues::with_fs(sessions_base.join("sessions"), Arc::clone(fs)),
            Arc::new(QueueActivityPublisher::new(Arc::clone(&self.bus), os_user)),
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        )
    }

    /// The queues of `os_user` that this daemon holds, and the door that writes their items'
    /// signals here — the door a sync that runs beside the queue's own edits (an assigned PR's
    /// state) writes through. `None` for a user with no sessions base.
    pub(super) fn local_queue_door(
        &self,
        os_user: &str,
    ) -> Option<(SessionWorkQueues, Arc<dyn QueueStateSync>)> {
        let sessions_base = (self.sessions_base_resolver)(os_user)?;
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let queues = SessionWorkQueues::with_fs(sessions_base.join("sessions"), Arc::clone(&fs));
        let door = self.store_door(os_user, &sessions_base, &fs);
        Some((queues, Arc::new(door)))
    }

    fn remote_service(&self, os_user: &str) -> Result<Arc<RemoteSignalsService>, StateSyncError> {
        let mut services = self.remote.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(service) = services.get(os_user) {
            return Ok(Arc::clone(service));
        }
        let sessions_base = (self.sessions_base_resolver)(os_user).ok_or_else(|| {
            StateSyncError::Store(format!("OS user {os_user} has no sessions base here"))
        })?;
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let door = SessionKeyedDoor::new(
            SessionWorkQueues::with_fs(sessions_base.join("sessions"), Arc::clone(&fs)),
            Arc::new(self.store_door(os_user, &sessions_base, &fs)),
        );
        let service = Arc::new(RemoteSignalsService::new(Arc::new(door)));
        services.insert(os_user.to_string(), Arc::clone(&service));
        Ok(service)
    }
}

impl RoutedDoors for QueueSyncHost {
    fn routed_for(&self, os_user: &str) -> Option<Arc<RoutedStateSync>> {
        QueueSyncHost::routed_for(self, os_user)
    }
}

impl QueueDoors for QueueSyncHost {
    fn doors_for(&self, os_user: &str) -> Option<(SessionWorkQueues, Arc<dyn QueueStateSync>)> {
        self.local_queue_door(os_user)
    }
}

#[async_trait]
impl RemoteSignalsApplier for QueueSyncHost {
    async fn apply_remote(
        &self,
        os_user: &str,
        batch: &RemoteItemSignals,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        self.remote_service(os_user)?.apply(batch).await
    }
}

/// Deliver `routed`'s outbox for the life of the daemon: once at the start, for what a previous run
/// left, then whenever a batch enters it, retrying with backoff while any batch waits.
fn spawn_delivery(routed: Arc<RoutedStateSync>, os_user: String) {
    let work = routed.work_waiting();
    tokio::spawn(async move {
        loop {
            let mut attempt = 0u32;
            loop {
                if let Err(e) = routed.deliver_pending().await {
                    log::error!("the queue sync outbox of {os_user} could not be delivered: {e}");
                }
                let still_waiting = routed.has_pending().unwrap_or_else(|e| {
                    log::error!("the queue sync outbox of {os_user} could not be read: {e}");
                    true
                });
                if !still_waiting {
                    break;
                }
                attempt = attempt.saturating_add(1);
                tokio::time::sleep(retry_delay(attempt)).await;
            }
            work.notified().await;
        }
    });
}
