//! Messages addressed to a target session's agent (#host-launch 4/5): the daemon
//! appends one JSON line per message to the worktree's messages file through the
//! target's shell, and the agent's `tddy-tools monitor` prints those lines. A target
//! has no daemon socket, so the file is the inbox.

use serde::Serialize;
use tddy_remote_shell::{ExecRequest, RemoteShell};

use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;

/// One message addressed to a target child, as its monitor prints it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutboundTargetMessage {
    pub message_id: String,
    pub from_session_id: String,
    pub to_session_id: String,
    pub text: String,
    pub sent_at_unix_ms: u64,
}

impl OutboundTargetMessage {
    /// This message as the one JSON line its monitor prints.
    pub fn to_line(&self) -> String {
        let mut line = serde_json::json!({
            "type": "message",
            "message_id": self.message_id,
            "from_session_id": self.from_session_id,
            "to_session_id": self.to_session_id,
            "text": self.text,
            "sent_at_unix_ms": self.sent_at_unix_ms,
        })
        .to_string();
        line.push('\n');
        line
    }
}

/// Append `message`'s line to the messages file of the worktree at `worktree_path` on
/// the target `shell` reaches, creating the file's directory first. One remote call:
/// one command with the line on its stdin, so a torn write never leaves a torn line.
pub async fn append_message_to_target(
    shell: &dyn RemoteShell,
    worktree_path: &std::path::Path,
    message: &OutboundTargetMessage,
) -> Result<(), String> {
    let messages_file = tddy_core::remote_messages_file_in(worktree_path);
    let directory = std::path::Path::new(&messages_file)
        .parent()
        .map(|parent| parent.to_string_lossy().into_owned())
        .unwrap_or_default();
    let command = format!(
        "mkdir -p {} && cat >> {}",
        crate::remote_hook_follower::shell_quote(&directory),
        crate::remote_hook_follower::shell_quote(&messages_file),
    );
    let output = shell
        .exec(ExecRequest::new(command).with_stdin(message.to_line()))
        .await
        .map_err(|error| {
            format!(
                "the message for the target session was not delivered to {}: {error}",
                worktree_path.display()
            )
        })?;
    if output.status != 0 {
        return Err(format!(
            "the message for the target session was not delivered to {}: {}",
            worktree_path.display(),
            String::from_utf8_lossy(&output.stderr).trim(),
        ));
    }
    Ok(())
}

/// The daemon's delivery of a session message to a target child: a
/// [`SessionNotificationSubscriber`] the daemon's notification bus carries, so a
/// message the orchestrator posts with `PostSessionMessage` — which the daemon
/// publishes on that bus — is appended to the child's worktree messages file
/// through the shell its hook log is followed through. A recipient with no
/// registered target follower is not wanted here; its inbox is the log, as before.
pub struct TargetInboxSubscriber {
    followers: crate::remote_hook_follower::RemoteHookFollowers,
}

impl TargetInboxSubscriber {
    pub fn new(followers: crate::remote_hook_follower::RemoteHookFollowers) -> Self {
        Self { followers }
    }
}

#[async_trait::async_trait]
impl SessionNotificationSubscriber for TargetInboxSubscriber {
    fn name(&self) -> &'static str {
        "target-inbox"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        notification
            .message
            .as_ref()
            .is_some_and(|message| self.followers.has_hook_follower(&message.to_session_id))
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let Some(message) = notification.message.as_ref() else {
            return Ok(());
        };
        let outbound = OutboundTargetMessage {
            message_id: message.message_id.clone(),
            from_session_id: notification.session_id.clone(),
            to_session_id: message.to_session_id.clone(),
            text: message.text.clone(),
            sent_at_unix_ms: notification.at_unix_ms,
        };
        self.followers
            .deliver_message_to(&outbound.to_session_id, &outbound)
            .await
            .map_err(anyhow::Error::msg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_daemon_kernel::session_notification::{
        SessionMessage, SessionNotificationKind, SessionNotificationSource,
    };

    fn a_notification(message: Option<SessionMessage>) -> SessionNotification {
        SessionNotification {
            session_id: "orchestrator-1".to_string(),
            os_user: "coder".to_string(),
            label: "orchestrator-1".to_string(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::Message,
            text: "rebase on main, please".to_string(),
            agent: None,
            question: None,
            ended: None,
            captured: None,
            activity_status: None,
            message,
            activity: None,
            passphrase: None,
            at_unix_ms: 123,
        }
    }

    fn a_message_for(child: &str) -> SessionMessage {
        SessionMessage {
            to_session_id: child.to_string(),
            message_id: "m-orch-1".to_string(),
            reply_to: None,
            text: "rebase on main, please".to_string(),
            to_daemon_instance_id: None,
        }
    }

    #[test]
    fn a_notification_without_a_message_wants_no_target_inbox() {
        // Given the subscriber over an empty registry
        let subscriber =
            TargetInboxSubscriber::new(crate::remote_hook_follower::RemoteHookFollowers::new());

        // When a notification with no message arrives
        let wanted = subscriber.wants(&a_notification(None));

        // Then it is not wanted: only a message has a target inbox
        assert!(!wanted);
    }

    #[test]
    fn a_message_for_an_unfollowed_session_wants_no_target_inbox() {
        // Given the subscriber over an empty registry
        let subscriber =
            TargetInboxSubscriber::new(crate::remote_hook_follower::RemoteHookFollowers::new());

        // When a message for a session nobody follows arrives
        let wanted = subscriber.wants(&a_notification(Some(a_message_for("child-session"))));

        // Then it is not wanted: its inbox is the hook log, as before
        assert!(!wanted);
    }

    #[tokio::test]
    async fn delivering_without_a_message_is_a_no_op() {
        // Given the subscriber over an empty registry
        let subscriber =
            TargetInboxSubscriber::new(crate::remote_hook_follower::RemoteHookFollowers::new());

        // When a notification with no message is delivered
        let delivered = subscriber.deliver(&a_notification(None)).await;

        // Then nothing is refused: there is nowhere to deliver it
        assert!(delivered.is_ok());
    }

    #[tokio::test]
    async fn delivering_for_an_unfollowed_session_is_refused_naming_it() {
        // Given the subscriber over an empty registry
        let subscriber =
            TargetInboxSubscriber::new(crate::remote_hook_follower::RemoteHookFollowers::new());

        // When a message for a session nobody follows is delivered
        let refused = subscriber
            .deliver(&a_notification(Some(a_message_for("child-session"))))
            .await;

        // Then the refusal names the session with no target inbox
        let refused = refused.expect_err("no inbox is a refusal");
        assert!(refused.to_string().contains("child-session"), "{refused}");
    }
}
