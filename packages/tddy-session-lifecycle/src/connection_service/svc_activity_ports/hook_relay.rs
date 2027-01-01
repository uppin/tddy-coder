//! How a target session's hook relay goes, published as that session's own notification: a
//! stalled or unreachable follower, a session no follower reads, a resume, a caught-up backlog.
//!
//! A target session's hooks and `tddy-tools send` messages reach this daemon only through the
//! follower of its hook log. When that follower stalls or is gone, nothing the session reports
//! arrives, and until 2027-01-01 nothing said so. The record is the session's own, so every watch
//! of the session sees it whatever kinds it asks for, the waker wakes an idle watcher for it, and
//! the operator's drawer shows it.

use crate::connection_service::DaemonSessionHost;
use tddy_agent_launch::remote_hook_follower::HookRelayHealth;
use tddy_daemon_kernel::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};

impl DaemonSessionHost {
    /// Publish `health` as a `hook_relay` notification of `session_id`, run as `os_user`. Refused,
    /// naming why, on a host with no notification bus or no sessions path for `os_user`.
    pub(crate) async fn publish_hook_relay_health(
        &self,
        session_id: &str,
        os_user: &str,
        health: &HookRelayHealth,
    ) -> Result<(), String> {
        let bus = self
            .session_notification_bus()
            .ok_or("this host has no session notification bus")?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| format!("no sessions path for {os_user}"))?;
        let agents = self.coding_agents.agents_shared();
        bus.publish(SessionNotification {
            label: tddy_session_activity::session_notification_publishing::resolve_session_label(
                &self.fs,
                Some(&*agents),
                &sessions_base,
                session_id,
            ),
            session_id: session_id.to_string(),
            os_user: os_user.to_string(),
            kind: if health.needs_attention() {
                SessionNotificationKind::AttentionRequired
            } else {
                SessionNotificationKind::Activity
            },
            source: SessionNotificationSource::HookRelay,
            text: health.text(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: tddy_daemon_kernel::now_unix_ms(),
            captured: None,
            passphrase: None,
        })
        .await;
        Ok(())
    }
}
