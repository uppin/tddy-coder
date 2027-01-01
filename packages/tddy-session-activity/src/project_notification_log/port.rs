//! [`ProjectNotifications`] over this host's [`ProjectNotificationLog`].

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription;

use super::ProjectNotificationLog;
use crate::api::notification_relay::{NotificationRelaying, RelayPorts};
use crate::api::project_notifications::{
    NotificationRead, NotificationWait, ProjectNotificationScope, ProjectNotifications,
    RelayedAppend, RelayedBatch,
};
use crate::codebase_connection::{
    codebase_connection_activity, follow_recovery_needed, follow_refusal_needs_recording,
    unreachable_host_activity, CodebaseHostTransition,
};
use crate::notification_relay::NotificationRelay;

#[async_trait]
impl ProjectNotifications for ProjectNotificationLog {
    fn read(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        limit: Option<usize>,
    ) -> Result<NotificationRead, String> {
        ProjectNotificationLog::read(self, scope, cursor, limit)
    }

    async fn wait(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        timeout: Duration,
    ) -> Result<NotificationWait, String> {
        ProjectNotificationLog::wait(self, scope, cursor, timeout).await
    }

    fn head_seq(&self, project_id: &str) -> u64 {
        ProjectNotificationLog::head_seq(self, project_id)
    }

    fn append_relayed(&self, batch: RelayedBatch) -> anyhow::Result<RelayedAppend> {
        ProjectNotificationLog::append_relayed(self, batch)
    }

    fn record_unreachable_follow(
        &self,
        project_id: &str,
        follow: &CodebaseHostSubscription,
        reason: &str,
        now_unix_ms: u64,
    ) -> anyhow::Result<()> {
        // A refusal already recorded is not recorded again: every renew retries the follow, and
        // the log says the host is unreachable once — until a follow succeeds and says otherwise.
        let newest = self
            .newest_codebase_connection_record_for(
                project_id,
                &follow.os_user,
                &follow.session_id,
                &follow.codebase_host,
            )
            .map(|(text, _)| text);
        if !follow_refusal_needs_recording(newest.as_deref()) {
            return Ok(());
        }
        let notification = unreachable_host_activity(
            &follow.session_id,
            &follow.os_user,
            &follow.label,
            &follow.codebase_host,
            reason,
            now_unix_ms,
        );
        self.record_about_a_session_elsewhere(
            project_id,
            &follow.os_user,
            &notification,
            &follow.codebase_host,
        )
    }

    fn record_follow_recovery(
        &self,
        project_id: &str,
        follow: &CodebaseHostSubscription,
        now_unix_ms: u64,
    ) -> anyhow::Result<()> {
        let Some((refusal_text, refused_at)) = self.newest_codebase_connection_record_for(
            project_id,
            &follow.os_user,
            &follow.session_id,
            &follow.codebase_host,
        ) else {
            return Ok(());
        };
        if !follow_recovery_needed(Some(refusal_text.as_str())) {
            return Ok(());
        }
        let notification = codebase_connection_activity(
            follow,
            &CodebaseHostTransition::Connected {
                codebase_host: follow.codebase_host.clone(),
                away_ms: Some(now_unix_ms.saturating_sub(refused_at)),
            },
            now_unix_ms,
        );
        self.record_about_a_session_elsewhere(
            project_id,
            &follow.os_user,
            &notification,
            &follow.codebase_host,
        )
    }

    fn open_relay(
        self: Arc<Self>,
        ports: Arc<dyn RelayPorts>,
        state_dir: &Path,
    ) -> anyhow::Result<Arc<dyn NotificationRelaying>> {
        let fs = Arc::clone(&self.fs);
        let relay = NotificationRelay::open_on(fs, self, ports, state_dir)?;
        Ok(Arc::new(relay))
    }
}
