//! The project notification log a [`DaemonSessionHost`] carries for the project-home inbox tools
//! (`#home-inbox` 7/8): installed by the composition root, read by the exec-tool handler.

use std::sync::Arc;

use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_session_activity::api::notification_publisher::NotificationPublisher;
use tddy_session_activity::api::project_notifications::ProjectNotifications;
use tddy_session_activity::api::session_labels::SessionLabels;
use tddy_session_activity::session_notification_publishing::SessionLabelRule;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install the project notification log the project-home notification tools read (builder
    /// pattern). The caller also registers it as a subscriber on the bus it installs with
    /// [`Self::with_session_notification_bus`]: this only lets the exec-tool handler reach it
    /// (`#home-inbox` 7/8).
    pub fn with_project_notification_log(mut self, log: Arc<dyn ProjectNotifications>) -> Self {
        self.installs.project_notification_log = Some(log);
        self
    }

    /// The project notification log installed with [`Self::with_project_notification_log`], or
    /// `None` on a host with none.
    pub fn project_notification_log(&self) -> Option<Arc<dyn ProjectNotifications>> {
        self.installs.project_notification_log.clone()
    }

    /// The notification bus installed with [`Self::with_session_notification_bus`], or `None` on a
    /// host with none: what a session's `PostSessionMessage` is published on (`#activity-wake`
    /// 5/5), so the log, the waker and the long polls see it as they see every notification.
    pub fn session_notification_bus(
        &self,
    ) -> Option<Arc<crate::session_notifications::SessionNotificationBus>> {
        self.installs.session_notification_bus.clone()
    }

    /// [`Self::session_notification_bus`] as the port a notification is raised through, for a
    /// caller that only publishes.
    pub fn notification_publisher(
        &self,
    ) -> Option<Arc<dyn NotificationPublisher<SessionNotification>>> {
        self.session_notification_bus()
            .map(|bus| bus as Arc<dyn NotificationPublisher<SessionNotification>>)
    }

    /// The label rule over this host's filesystem, without its coding agents.
    pub fn labels_without_agents(&self) -> Arc<dyn SessionLabels> {
        Arc::new(SessionLabelRule::new(self.fs(), None))
    }
}
