//! A host's watch store read against its notification log: the [`SessionWatches`],
//! [`SessionWaits`] and [`SessionInbox`] the daemon's tools follow sessions through.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::SessionWatchStore;
use crate::api::session_inbox::{InboxMessage, InboxRead, SessionInbox};
use crate::api::session_waits::{
    PendingWait, SessionWaits, WaitRegistration, WaitScope, WaitStopCause, WaitStopRefusal,
    WaitStopped,
};
use crate::api::session_watches::{
    ListedWatch, SessionWatch, SessionWatches, StreamBatch, StreamPick, StreamRefusal,
    WakeDelivery, WatchDelivery, WatchFilter, WatchOptions, WatchOwner,
};
use crate::project_notification_log::ProjectNotificationLog;

/// The watches of `store`, matched against `log`.
pub struct LoggedSessionWatches {
    pub store: Arc<SessionWatchStore>,
    pub log: Arc<ProjectNotificationLog>,
}

#[async_trait]
impl SessionWatches for LoggedSessionWatches {
    async fn create(
        &self,
        owner: &WatchOwner,
        filter: WatchFilter,
        options: WatchOptions,
        ttl: Duration,
        now_unix_ms: u64,
    ) -> Result<SessionWatch, String> {
        self.store
            .create(owner, filter, options, ttl, &self.log, now_unix_ms)
            .await
    }

    async fn list(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<ListedWatch> {
        self.store.list(owner, &self.log, now_unix_ms).await
    }

    async fn renew(
        &self,
        owner: &WatchOwner,
        watch_id: &str,
        ttl: Duration,
        wake_when_idle: Option<bool>,
        now_unix_ms: u64,
    ) -> Result<SessionWatch, String> {
        self.store
            .renew(owner, watch_id, ttl, wake_when_idle, now_unix_ms)
            .await
    }

    async fn cancel(&self, owner: &WatchOwner, watch_id: &str) -> Result<(), String> {
        self.store.cancel(owner, watch_id).await
    }

    async fn take_delivery_leaving(
        &self,
        owner: &WatchOwner,
        now_unix_ms: u64,
        left: &[String],
    ) -> WatchDelivery {
        self.store
            .take_delivery_leaving(owner, &self.log, now_unix_ms, left)
            .await
    }

    async fn deliver_wake(
        &self,
        owner: &WatchOwner,
        now_unix_ms: u64,
        deliver: WakeDelivery,
    ) -> Result<bool, String> {
        self.store
            .deliver_wake_with(owner, &self.log, now_unix_ms, deliver)
            .await
    }

    async fn has_live_waking_watches(&self, owner: &WatchOwner, now_unix_ms: u64) -> bool {
        self.store
            .has_live_waking_watches(owner, &self.log, now_unix_ms)
            .await
    }

    async fn take_stream_batch_picking(
        &self,
        owner: &WatchOwner,
        stream_id: Option<&str>,
        watch_ids: &[String],
        ack_seq: Option<u64>,
        pick: &StreamPick,
        now_unix_ms: u64,
    ) -> Result<StreamBatch, StreamRefusal> {
        self.store
            .take_stream_batch_picking(
                owner,
                stream_id,
                watch_ids,
                ack_seq,
                pick,
                &self.log,
                now_unix_ms,
            )
            .await
    }

    async fn has_activity_watch(&self, project_id: &str) -> bool {
        self.store.has_activity_watch(project_id).await
    }

    async fn wants_activity(
        &self,
        project_id: &str,
        session_id: &str,
        orchestrator_session_id: Option<&str>,
    ) -> bool {
        self.store
            .wants_activity(project_id, session_id, orchestrator_session_id)
            .await
    }
}

impl SessionWaits for LoggedSessionWatches {
    fn register_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        scope: WaitScope,
        deadline_unix_ms: u64,
        now_unix_ms: u64,
    ) -> WaitRegistration {
        self.store
            .register_wait(owner, wait_id, scope, deadline_unix_ms, now_unix_ms)
    }

    fn pending_waits_of(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<PendingWait> {
        self.store.pending_waits_of(owner, now_unix_ms)
    }

    fn pending_waits_in_project(&self, project_id: &str, now_unix_ms: u64) -> Vec<PendingWait> {
        self.store.pending_waits_in_project(project_id, now_unix_ms)
    }

    fn stop_own_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal> {
        self.store.stop_own_wait(owner, wait_id, now_unix_ms)
    }

    fn cancel_wait(
        &self,
        project_id: &str,
        wait_id: &str,
        os_user: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal> {
        self.store
            .cancel_wait(project_id, wait_id, os_user, now_unix_ms)
    }

    fn watch_wait_stop(
        &self,
        wait_id: &str,
    ) -> tokio::sync::watch::Receiver<Option<WaitStopCause>> {
        self.store.watch_wait_stop(wait_id)
    }
}

#[async_trait]
impl SessionInbox for LoggedSessionWatches {
    async fn read_messages(
        &self,
        recipient: &WatchOwner,
        after_message_id: Option<&str>,
        limit: Option<usize>,
        now_unix_ms: u64,
    ) -> Result<InboxRead, String> {
        self.store
            .read_messages(recipient, after_message_id, limit, &self.log, now_unix_ms)
            .await
    }

    fn received_message(&self, recipient: &WatchOwner, message_id: &str) -> Option<InboxMessage> {
        self.store
            .received_message(recipient, message_id, &self.log)
    }
}
