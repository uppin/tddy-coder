//! Messages addressed to a target session's agent (#host-launch 4/5): the daemon
//! appends one JSON line per message to the worktree's messages file through the
//! target's shell, and the agent's `tddy-tools monitor` prints those lines. A target
//! has no daemon socket, so the file is the inbox.

use serde::Serialize;
use tddy_remote_shell::RemoteShell;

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
/// the target `shell` reaches, creating the file's directory first. One remote call.
// TODO(n4): implement append_message_to_target
pub async fn append_message_to_target(
    _shell: &dyn RemoteShell,
    _worktree_path: &std::path::Path,
    _message: &OutboundTargetMessage,
) -> Result<(), String> {
    todo!("n4: implement append_message_to_target")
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
impl tddy_session_activity::session_notifications::SessionNotificationSubscriber
    for TargetInboxSubscriber
{
    fn name(&self) -> &'static str {
        "target-inbox"
    }

    fn wants(
        &self,
        _notification: &tddy_session_activity::session_notifications::SessionNotification,
    ) -> bool {
        todo!("n4: implement TargetInboxSubscriber::wants")
    }

    async fn deliver(
        &self,
        _notification: &tddy_session_activity::session_notifications::SessionNotification,
    ) -> anyhow::Result<()> {
        todo!("n4: implement TargetInboxSubscriber::deliver")
    }
}
