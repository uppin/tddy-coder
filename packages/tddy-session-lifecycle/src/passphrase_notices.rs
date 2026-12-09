//! A session's pending key passphrase, published on the session notification bus so its owner
//! sees it in the inbox and on the Desktop (`#key-unlock` 2/7).
//!
//! The host prompt registry tells [`PassphraseNoticePublisher`] when it issues a prompt and when
//! one stops being answerable. A prompt that belongs to a session becomes a
//! [`SessionNotificationSource::PendingPassphrase`] notification for that session's OS user:
//! attention required while it waits, activity once resolved. A prompt with no session (the Hosts
//! screen's add-key, a desktop's credentials) publishes nothing.
//!
//! The notification names the prompt, its host and the operation, **never the key path**: the bus
//! is scoped to the OS user, while a prompt belongs to the GitHub user it was raised for.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md

use std::sync::Arc;

use tddy_daemon_kernel::SessionsBaseResolver;
use tddy_host_service::host_prompts::{PendingPrompt, PromptLifecycleSink, PromptResolution};

use crate::session_notifications::SessionNotificationBus;

/// Maps the GitHub user a prompt was raised for to the OS user whose sessions it belongs to
/// (`DaemonConfig::os_user_for_github`).
pub type OsUserForGithub = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Publishes a session's pending passphrase prompts on the bus.
pub struct PassphraseNoticePublisher {
    bus: Arc<SessionNotificationBus>,
    os_user_for_github: OsUserForGithub,
    sessions_base_for: SessionsBaseResolver,
    agents: Option<Arc<tddy_coding_agent_specs::CodingAgentRegistry>>,
    daemon_instance_id: String,
}

impl PassphraseNoticePublisher {
    /// A publisher for this daemon (`daemon_instance_id`), labelling sessions the way the drawer
    /// does.
    #[must_use]
    pub fn new(
        bus: Arc<SessionNotificationBus>,
        os_user_for_github: OsUserForGithub,
        sessions_base_for: SessionsBaseResolver,
        agents: Option<Arc<tddy_coding_agent_specs::CodingAgentRegistry>>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            bus,
            os_user_for_github,
            sessions_base_for,
            agents,
            daemon_instance_id: daemon_instance_id.into(),
        }
    }
}

impl PromptLifecycleSink for PassphraseNoticePublisher {
    fn issued(&self, prompt: &PendingPrompt) {
        // TODO(prompt-inbox): implement — attention required, for the session's OS user.
        let _ = (
            prompt,
            &self.bus,
            &self.os_user_for_github,
            &self.sessions_base_for,
            &self.agents,
            &self.daemon_instance_id,
        );
        todo!("prompt-inbox: PassphraseNoticePublisher::issued")
    }

    fn resolved(&self, prompt_id: &str, how: PromptResolution) {
        // TODO(prompt-inbox): implement — the same notice, `resolved`, as activity.
        let _ = (prompt_id, how);
        todo!("prompt-inbox: PassphraseNoticePublisher::resolved")
    }
}
