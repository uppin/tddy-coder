//! The capture step of a termination (`#hard-stop` 2/5): an agent still running when its grace
//! runs out is captured — root in depth, tree shallowly ([`tddy_process_capture`]) — before the
//! `terminate_session` task SIGKILLs it.
//!
//! The step is bounded by [`CaptureStep::budget`]: a capture that has not finished by then is
//! abandoned and the agent killed regardless. Cancelling the task abandons the capture at once.
//! The capture directory is named in the task log, the daemon log (warn), the stop's answer
//! (`SignalSessionResponse.capture_path`) and, through [`CaptureAnnouncer`], an AttentionRequired
//! [`AgentCaptured`] notification.
//!
//! [`AgentCaptured`]: tddy_daemon_kernel::session_notification::SessionNotificationSource::AgentCaptured
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-capture.md

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_daemon_kernel::session_notification::{
    CaptureNotice, SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_process_capture::{CaptureReport, CaptureRequest};
use tddy_session_activity::session_notifications::SessionNotificationBus;

use crate::metrics_api::ProcessReader;

/// Where, under a session's directory, its captures are written: one directory per capture.
pub const FREEZE_CAPTURES_DIR: &str = "artifacts/freeze-captures";

/// What captures a process. [`OsCapturer`] in the daemon; a test substitutes one it controls.
#[async_trait]
pub trait AgentCapturer: Send + Sync {
    async fn capture(&self, request: CaptureRequest) -> io::Result<CaptureReport>;
}

/// The OS's own tools, through [`tddy_process_capture::capture_process`].
pub struct OsCapturer {
    /// Lists the captured agent's process tree.
    pub processes: Arc<dyn ProcessReader>,
}

#[async_trait]
impl AgentCapturer for OsCapturer {
    async fn capture(&self, request: CaptureRequest) -> io::Result<CaptureReport> {
        tddy_process_capture::capture_process(request, self.processes.as_ref()).await
    }
}

/// The captures directory of the session whose directory is `session_dir`:
/// `<session_dir>/`[`FREEZE_CAPTURES_DIR`].
#[must_use]
pub fn freeze_captures_dir(session_dir: &Path) -> PathBuf {
    session_dir.join(FREEZE_CAPTURES_DIR)
}

/// How a termination captures an agent still running when its grace runs out.
pub struct CaptureStep {
    pub capturer: Arc<dyn AgentCapturer>,
    /// The session's captures directory ([`freeze_captures_dir`]).
    pub into: PathBuf,
    /// `session_stop.capture_budget_secs`: the step's bound, after which the agent is killed
    /// whether or not the capture finished.
    pub budget: Duration,
    /// Who is told a capture was taken; `None` tells nobody but the logs.
    pub announce: Option<CaptureAnnouncer>,
}

/// Publishes a capture as an AttentionRequired notification of the session it belongs to.
pub struct CaptureAnnouncer {
    pub bus: Arc<SessionNotificationBus>,
    pub session_id: String,
    /// The session's owner: the OS user whose sessions directory holds it.
    pub os_user: String,
    /// The session's display label.
    pub label: String,
}

impl CaptureAnnouncer {
    /// Publish the capture at `path` of `pid`: the operator learns a frozen agent left
    /// something to read.
    pub async fn publish(&self, trigger: &str, pid: u32, path: PathBuf) {
        self.bus
            .publish(notification_for_capture(
                &self.session_id,
                &self.os_user,
                &self.label,
                CaptureNotice {
                    trigger: trigger.to_string(),
                    path,
                    pid,
                },
                tddy_daemon_kernel::now_unix_ms(),
            ))
            .await;
    }
}

/// The notification a capture raises: AttentionRequired, source
/// [`AgentCaptured`](tddy_daemon_kernel::session_notification::SessionNotificationSource::AgentCaptured), one line of text naming the session, the pid and
/// the capture directory, and the capture itself in `captured`.
#[must_use]
pub fn notification_for_capture(
    session_id: &str,
    os_user: &str,
    label: &str,
    notice: CaptureNotice,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: session_id.to_string(),
        os_user: os_user.to_string(),
        label: label.to_string(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::AgentCaptured,
        text: format!(
            "\u{1f4f8} Session {label}: agent {} outlived its stop grace; captured to {}",
            notice.pid,
            notice.path.display(),
        ),
        agent: None,
        question: None,
        ended: None,
        captured: Some(notice),
        activity_status: None,
        message: None,
        activity: None,
        passphrase: None,
        at_unix_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_daemon_kernel::session_notification::{
        SessionNotificationKind, SessionNotificationSource,
    };

    #[test]
    fn a_capture_raises_an_attention_notification_naming_its_directory() {
        // Given a capture of pid 4242 of session s-1
        let notice = CaptureNotice {
            trigger: "stop-grace-expired".to_string(),
            path: PathBuf::from(
                "/sessions/s-1/artifacts/freeze-captures/20261209T120000Z-stop-grace-expired",
            ),
            pid: 4242,
        };

        // When its notification is built
        let notification = notification_for_capture("s-1", "dev", "fix login", notice.clone(), 7);

        // Then it asks for the operator's attention, says what was captured and where, and
        // carries the capture
        assert_eq!(notification.session_id, "s-1");
        assert_eq!(notification.os_user, "dev");
        assert_eq!(
            notification.kind,
            SessionNotificationKind::AttentionRequired
        );
        assert_eq!(
            notification.source,
            SessionNotificationSource::AgentCaptured
        );
        assert!(
            notification.text.contains("fix login"),
            "{}",
            notification.text
        );
        assert!(notification.text.contains("4242"), "{}", notification.text);
        assert!(
            notification
                .text
                .contains(&notice.path.display().to_string()),
            "{}",
            notification.text
        );
        assert_eq!(notification.captured, Some(notice));
        assert_eq!(notification.at_unix_ms, 7);
    }

    #[test]
    fn a_sessions_captures_live_under_its_artifacts() {
        assert_eq!(
            freeze_captures_dir(Path::new("/sessions/s-1")),
            PathBuf::from("/sessions/s-1/artifacts/freeze-captures")
        );
    }
}
