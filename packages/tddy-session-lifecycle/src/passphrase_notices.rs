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
//! The publisher also owns expiry *timing*: the registry reports that a prompt expired only when
//! its map is next touched, so the resolution an expiry produces is published by a task the
//! publisher itself sleeps to `expires_at` — an expiry with no further registry activity still
//! publishes its resolution.
//!
//! PRD: docs/dev/1-WIP/2026-12-09-key-unlock-prompt-inbox-prd.md

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_daemon_kernel::session_notification::{
    PassphraseKind, PassphraseNotice, SessionNotification, SessionNotificationKind,
    SessionNotificationSource,
};
use tddy_daemon_kernel::{now_unix_ms, SessionsBaseResolver};
use tddy_host_service::host_prompts::{
    PendingPrompt, PromptLifecycleSink, PromptOperation, PromptResolution,
};
use tddy_ssh_key_api::api::KeyOperation;

use crate::session_notifications::SessionNotificationBus;

/// Maps the GitHub user a prompt was raised for to the OS user whose sessions it belongs to
/// (`DaemonConfig::os_user_for_github`).
pub type OsUserForGithub = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// A prompt whose resolution has not been published yet, kept until the publisher has announced it.
#[derive(Debug, Clone)]
struct Waiting {
    session_id: String,
    os_user: String,
    label: String,
    operation: PromptOperation,
    kind: PassphraseKind,
    /// What the operator calls the daemon that raised the prompt; named by a vault prompt's
    /// notice (`None` for a key prompt, whose texts name the key instead).
    daemon_label: Option<String>,
    expires_at_unix_ms: i64,
    /// Set the first time a resolution is published, so the registry's notification and the expiry
    /// task cannot both announce the same prompt.
    resolved: bool,
}

/// The word a resolution's text names its `how` by.
fn resolution_word(how: PromptResolution) -> &'static str {
    match how {
        PromptResolution::Answered => "answered",
        PromptResolution::Expired => "expired",
        PromptResolution::Cancelled => "cancelled",
        PromptResolution::Declined => "declined",
    }
}

/// The short word an operation is named by in the notification's text.
fn operation_word(operation: PromptOperation) -> &'static str {
    match operation {
        PromptOperation::Key(KeyOperation::Clone) => "clone",
        PromptOperation::Key(KeyOperation::Fetch) => "fetch",
        PromptOperation::Key(KeyOperation::Push) => "push",
        PromptOperation::Key(KeyOperation::WorktreeSync) => "worktree sync",
        PromptOperation::Key(KeyOperation::AddProject) => "add project",
        PromptOperation::Key(KeyOperation::AgentGit) => "agent git",
        PromptOperation::Key(KeyOperation::TargetConnection) => "target connection",
        PromptOperation::Vault(tddy_accounts::VaultOperation::SessionStart) => "session start",
        PromptOperation::Vault(tddy_accounts::VaultOperation::AgentGithub) => "agent github",
        PromptOperation::Vault(tddy_accounts::VaultOperation::WorkItemGit) => "work item git",
        PromptOperation::Vault(tddy_accounts::VaultOperation::WorkQueue) => "work queue",
        PromptOperation::Vault(tddy_accounts::VaultOperation::Resume) => "resume",
    }
}

/// Publishes a session's pending passphrase prompts on the bus.
pub struct PassphraseNoticePublisher {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    bus: Arc<SessionNotificationBus>,
    os_user_for_github: OsUserForGithub,
    sessions_base_for: SessionsBaseResolver,
    agents: Option<Arc<tddy_coding_agent_specs::CodingAgentRegistry>>,
    daemon_instance_id: String,
    waiting: Arc<Mutex<HashMap<String, Waiting>>>,
}

impl PassphraseNoticePublisher {
    /// A publisher for this daemon (`daemon_instance_id`), labelling sessions the way the drawer
    /// does.
    #[must_use]
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        bus: Arc<SessionNotificationBus>,
        os_user_for_github: OsUserForGithub,
        sessions_base_for: SessionsBaseResolver,
        agents: Option<Arc<tddy_coding_agent_specs::CodingAgentRegistry>>,
        daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            fs,
            bus,
            os_user_for_github,
            sessions_base_for,
            agents,
            daemon_instance_id: daemon_instance_id.into(),
            waiting: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// `prompt`'s owner's session, or `None` when the prompt belongs to no session and so is
    /// published nowhere.
    fn session_of(prompt: &PendingPrompt) -> Option<&str> {
        prompt
            .context
            .as_ref()
            .and_then(|context| context.session_id.as_deref())
    }

    /// Publishes `notification` on the bus, on its own task: `publish` is async and this trait's
    /// methods are sync, so the registry's thread is never held for the publication.
    fn spawn_publication(&self, notification: SessionNotification) {
        let bus = Arc::clone(&self.bus);
        tokio::spawn(async move { bus.publish(notification).await });
    }

    /// Sleeps to `prompt`'s expiry and publishes its resolution then, unless somebody answered,
    /// cancelled or announced it first. The registry reaps expired prompts only when its map is
    /// next touched, so this task — not the registry — is what makes an expiry with no further
    /// registry activity still publish its resolution.
    ///
    /// Only a prompt of a session reaches here — `issued` returns before this for one of none —
    /// and the waiting map it reads is written by the same `issued`, so an unannounced entry is
    /// always this prompt's.
    fn spawn_expiry_task(&self, prompt: &PendingPrompt) {
        let waiting_map = Arc::clone(&self.waiting);
        let bus = Arc::clone(&self.bus);
        let daemon_instance_id = self.daemon_instance_id.clone();
        let prompt_id = prompt.prompt_id.clone();
        let now = i64::try_from(now_unix_ms()).unwrap_or(i64::MAX);
        let remaining_ms = prompt.expires_at_unix_ms.saturating_sub(now).max(0) as u64;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(remaining_ms)).await;
            let waiting = {
                let mut waiting_map = waiting_map.lock().unwrap_or_else(|e| e.into_inner());
                match waiting_map.get_mut(&prompt_id) {
                    Some(waiting) if !waiting.resolved => {
                        waiting.resolved = true;
                        Some(waiting.clone())
                    }
                    // Already announced — by the registry's own notification, or by an answer.
                    _ => None,
                }
            };
            if let Some(waiting) = waiting {
                bus.publish(resolution_notification(
                    &waiting,
                    &prompt_id,
                    &daemon_instance_id,
                    PromptResolution::Expired,
                ))
                .await;
            }
        });
    }
}

impl PromptLifecycleSink for PassphraseNoticePublisher {
    fn issued(&self, prompt: &PendingPrompt) {
        let Some(session_id) = Self::session_of(prompt) else {
            // A prompt of no session — the Hosts screen's add-key, a desktop's credentials —
            // publishes nothing: the inbox item and the Desktop notice are a session's.
            return;
        };
        let Some(os_user) = (self.os_user_for_github)(&prompt.issued_for) else {
            log::debug!(
                target: "tddy_daemon::passphrase_notices",
                "prompt {} was raised for GitHub user {}, who maps to no OS user: it is not \
                 published",
                prompt.prompt_id,
                prompt.issued_for
            );
            return;
        };
        let Some(sessions_base) = (self.sessions_base_for)(&os_user) else {
            log::warn!(
                target: "tddy_daemon::passphrase_notices",
                "session {session_id} waits on the passphrase of prompt {}, whose owner \
                 {os_user} has no sessions base: it is not published",
                prompt.prompt_id
            );
            return;
        };
        let label = tddy_session_activity::session_notification_publishing::resolve_session_label(
            &self.fs,
            self.agents
                .as_deref()
                .map(|agents| agents as &dyn tddy_coding_agent_specs::CodingAgents),
            &sessions_base,
            session_id,
        );
        let context = prompt
            .context
            .as_ref()
            .expect("the session above came from this context");
        let waiting = Waiting {
            session_id: session_id.to_string(),
            os_user,
            label,
            operation: context.operation,
            kind: match context.operation {
                PromptOperation::Key(_) => PassphraseKind::SshKey,
                PromptOperation::Vault(_) => PassphraseKind::CredentialVault,
            },
            daemon_label: context.daemon_label.clone(),
            expires_at_unix_ms: prompt.expires_at_unix_ms,
            resolved: false,
        };
        {
            // Recorded before the notification goes out, so a resolution arriving before the
            // publication task is even spawned still finds the prompt it resolves.
            let mut waiting_map = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
            waiting_map.insert(prompt.prompt_id.clone(), waiting.clone());
        }
        self.spawn_publication(pending_notification(
            &waiting,
            &prompt.prompt_id,
            &self.daemon_instance_id,
        ));
        self.spawn_expiry_task(prompt);
    }

    fn resolved(&self, prompt_id: &str, how: PromptResolution) {
        let waiting = {
            let mut waiting_map = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
            match waiting_map.get_mut(prompt_id) {
                Some(waiting) if !waiting.resolved => {
                    waiting.resolved = true;
                    Some(waiting.clone())
                }
                // Already announced once — by the registry or by this publisher's own expiry task.
                // A resolution is published once, whichever of the two got there first.
                _ => None,
            }
        };
        if let Some(waiting) = waiting {
            self.spawn_publication(resolution_notification(
                &waiting,
                prompt_id,
                &self.daemon_instance_id,
                how,
            ));
        }
    }
}

/// The attention notification a waiting prompt raises for its session's owner.
fn pending_notification(
    waiting: &Waiting,
    prompt_id: &str,
    daemon_instance_id: &str,
) -> SessionNotification {
    let what = match waiting.kind {
        PassphraseKind::SshKey => format!(
            "waits for your SSH key passphrase ({})",
            operation_word(waiting.operation)
        ),
        PassphraseKind::CredentialVault => format!(
            "waits for your credential vault passphrase on {}",
            waiting.daemon_label.as_deref().unwrap_or("this daemon")
        ),
    };
    notification(
        waiting,
        prompt_id,
        daemon_instance_id,
        SessionNotificationKind::AttentionRequired,
        false,
        &what,
    )
}

/// The activity notification a resolution raises for the same session.
fn resolution_notification(
    waiting: &Waiting,
    prompt_id: &str,
    daemon_instance_id: &str,
    how: PromptResolution,
) -> SessionNotification {
    let what = match waiting.kind {
        PassphraseKind::SshKey => format!(
            "SSH key passphrase {} ({})",
            resolution_word(how),
            operation_word(waiting.operation)
        ),
        PassphraseKind::CredentialVault => format!(
            "credential vault passphrase {} on {}",
            resolution_word(how),
            waiting.daemon_label.as_deref().unwrap_or("this daemon")
        ),
    };
    notification(
        waiting,
        prompt_id,
        daemon_instance_id,
        SessionNotificationKind::Activity,
        true,
        &what,
    )
}

/// The one shape both the waiting and the resolved notification take. `text` names the session,
/// the operation and what became of the prompt — and never the key path: the bus is scoped to the
/// OS user, while a prompt belongs to the GitHub user it was raised for.
fn notification(
    waiting: &Waiting,
    prompt_id: &str,
    daemon_instance_id: &str,
    kind: SessionNotificationKind,
    resolved: bool,
    what: &str,
) -> SessionNotification {
    let emoji = match waiting.kind {
        PassphraseKind::SshKey => "🔑",
        PassphraseKind::CredentialVault => "🔐",
    };
    SessionNotification {
        session_id: waiting.session_id.clone(),
        os_user: waiting.os_user.clone(),
        label: waiting.label.clone(),
        kind,
        source: SessionNotificationSource::PendingPassphrase,
        text: format!("{emoji} Session {}: {what}", waiting.label),
        agent: None,
        question: None,
        ended: None,
        captured: None,
        activity_status: None,
        message: None,
        activity: None,
        passphrase: Some(PassphraseNotice {
            daemon_instance_id: daemon_instance_id.to_string(),
            prompt_id: prompt_id.to_string(),
            // No key operation applies to a vault prompt; the wire mapping reports
            // `vault_operation` for the vault kind, so this is never read for one.
            operation: match waiting.operation {
                PromptOperation::Key(operation) => operation,
                PromptOperation::Vault(_) => KeyOperation::Clone,
            },
            expires_at_unix_ms: waiting.expires_at_unix_ms,
            resolved,
            kind: waiting.kind,
            vault_operation: match waiting.operation {
                PromptOperation::Key(_) => None,
                PromptOperation::Vault(operation) => Some(operation),
            },
        }),
        at_unix_ms: now_unix_ms(),
    }
}
