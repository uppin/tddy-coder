//! A target session's agent asking for its git's SSH key mid-session (`#key-unlock` 7/7).
//!
//! The key a target session's git uses is checked at start and resume (#1104), but it can leave the
//! target's agent later: its lifetime ends, the target restarts its agent, someone runs
//! `ssh-add -D`. The agent's git reaches ssh through `tddy-tools git-ssh`, which asks the session's
//! daemon (`SettleOwnSshKey`). [`TargetSshKeyHandler`] answers it: it settles the key **on the
//! target** with n1's loader, asking the session's owner with the mid-session wait and the context
//! `{session, AgentGit}`, and loads it into the target's agent with `ssh-add -t <lifetime>`.
//!
//! [`TargetSessionsSshKeys`] is the daemon-wide side of that: the port the activity service holds,
//! which resolves one of this host's target sessions to its owner and its target's shell, and hands
//! the request to a [`TargetSshKeyHandler`] for it.
//!
//! A session that forwards the operator's agent is never checked (#1102).

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::toolcall::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_remote_shell::RemoteShell;
use tddy_session_activity_api::api::own_session_ssh_keys::{
    OwnSessionSshKeys, SharedOwnSessionSshKeys,
};
use tddy_session_split::service_util::InstalledAgentSockets;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key_api::api::{
    KeyLoading, KeyOperation, KeyPrompting, KeyRefusal, KeySettler, OperatorPassphrase,
    PromptContext, PromptWait, SshDestination,
};

use crate::launch_ports::LaunchSessions;
use crate::session_ssh_key::SessionSshKeyHandler;
use crate::tab_target_shell::TabTargetShell;

/// Answers one target session's `ssh-key` requests, for its owner.
pub struct TargetSshKeyHandler {
    /// What settles the key.
    pub key_settler: Arc<dyn KeySettler>,
    /// The GitHub user who owns the session: the one asked.
    pub owner: String,
    pub session_id: String,
    /// The session's target, where the key and the agent are.
    pub target_shell: Arc<dyn RemoteShell>,
    pub asker: Arc<dyn OperatorPassphrase>,
    /// The lifetime, and `KeySite::Target`.
    pub loading: KeyLoading,
}

#[async_trait]
impl SshKeyHandler for TargetSshKeyHandler {
    async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse {
        let destination = SshDestination::to(request.host).with_options(request.options);
        let prompting = KeyPrompting::AskOperator {
            operator: &self.owner,
            asker: &*self.asker,
            wait: PromptWait::MidSession,
            context: PromptContext {
                session_id: Some(self.session_id.clone()),
                operation: KeyOperation::AgentGit,
            },
        };
        match self
            .key_settler
            .settle_key(&*self.target_shell, &destination, prompting, &self.loading)
            .await
        {
            Ok(_) => SshKeyResponse::ready(),
            Err(KeyRefusal::Unanswered { .. }) => SshKeyResponse::Expired,
            Err(KeyRefusal::NotAnswered { .. }) => SshKeyResponse::Cancelled,
            Err(refusal) => SshKeyResponse::Refused {
                // The refusal's own words name the machine, the key and the fix — never a secret.
                reason: refusal.to_string(),
            },
        }
    }
}

/// The dependencies [`DaemonOwnSessionSshKeys`] settles both local daemon-host sessions and
/// target sessions with.
pub struct OwnSessionSshKeyDeps {
    pub key_settler: Arc<dyn KeySettler>,
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub tddy_data_dir: PathBuf,
    pub tab_target_shell: Arc<dyn TabTargetShell>,
    pub spawn_backend: SpawnBackendChoice,
    pub agent_sockets: Arc<dyn AgentSocketResolver>,
    pub asker: Option<Arc<dyn OperatorPassphrase>>,
    pub daemon_host_loading: KeyLoading,
    pub target_loading: KeyLoading,
}

/// Settles any session's SSH key on this daemon — locally via `SessionSshKeyHandler` when the
/// session records no target, or on its target via [`TargetSshKeyHandler`] when it does.
pub struct DaemonOwnSessionSshKeys {
    pub deps: OwnSessionSshKeyDeps,
}

#[async_trait]
impl OwnSessionSshKeys for DaemonOwnSessionSshKeys {
    async fn settle(
        &self,
        os_user: &str,
        session_id: &str,
        request: SshKeyRequest,
    ) -> SshKeyResponse {
        let refused = |reason: String| SshKeyResponse::Refused { reason };

        if let Err(error) = tddy_core::session_lifecycle::validate_session_id_segment(session_id) {
            return refused(error.message().to_string());
        }
        let Some(sessions_base) = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.deps.tddy_data_dir),
        ) else {
            return refused(format!(
                "the sessions of {os_user} are not on this host, so session {session_id} has no \
                 key to settle here"
            ));
        };
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        let metadata = match tddy_core::read_session_metadata_on(&*self.deps.fs, &session_dir) {
            Ok(metadata) => metadata,
            Err(_) => {
                return refused(format!(
                    "the record of session {session_id} could not be read"
                ));
            }
        };
        let Some(owner) = metadata
            .owner_subject
            .as_deref()
            .filter(|owner| !owner.is_empty())
        else {
            return refused(format!(
                "session {session_id} records no owner to ask about its SSH key"
            ));
        };
        let Some(asker) = self.deps.asker.clone() else {
            return refused(
                "this host has no askpass endpoint to ask the session's owner through".to_string(),
            );
        };
        if metadata.target.is_none() {
            return self
                .local_handler(os_user, session_id, owner, asker)
                .ssh_key(request)
                .await;
        }
        let target = match self.deps.tab_target_shell.target_of(&session_dir, owner) {
            Ok(target) => target,
            Err(status) => return refused(status.message().to_string()),
        };
        let handler = TargetSshKeyHandler {
            key_settler: self.deps.key_settler.clone(),
            owner: owner.to_string(),
            session_id: session_id.to_string(),
            target_shell: target.shell,
            asker,
            loading: self.deps.target_loading.clone(),
        };
        handler.ssh_key(request).await
    }
}

impl DaemonOwnSessionSshKeys {
    /// The handler for a session that runs on this daemon host: its keys and agent are those of
    /// `os_user`, whose agent socket the host resolves (none resolved leaves the settle to refuse
    /// readably, naming the machine).
    fn local_handler(
        &self,
        os_user: &str,
        session_id: &str,
        owner: &str,
        asker: Arc<dyn OperatorPassphrase>,
    ) -> SessionSshKeyHandler {
        let agent_socket = self.deps.agent_sockets.socket_for(os_user).unwrap_or_else(|error| {
            log::warn!(
                target: "tddy_agent_launch::target_ssh_key",
                "session {session_id}'s ssh-key handler gets no agent socket for {os_user}: {error}"
            );
            None
        });
        SessionSshKeyHandler {
            key_settler: self.deps.key_settler.clone(),
            fs: self.deps.fs.clone(),
            owner: owner.to_string(),
            os_user: os_user.to_string(),
            session_id: session_id.to_string(),
            backend: self.deps.spawn_backend.clone(),
            agent_socket,
            asker,
            loading: self.deps.daemon_host_loading.clone(),
        }
    }
}

/// The activity service's port for every session this daemon holds
/// ([`LaunchSessions::own_session_ssh_keys`]): one request is settled by the handler of the
/// session it names, whose owner and placement are read from the session's record here.
pub struct TargetSessionsSshKeys {
    pub launch: LaunchSessions,
}

#[async_trait]
impl OwnSessionSshKeys for TargetSessionsSshKeys {
    async fn settle(
        &self,
        os_user: &str,
        session_id: &str,
        request: SshKeyRequest,
    ) -> SshKeyResponse {
        DaemonOwnSessionSshKeys {
            deps: OwnSessionSshKeyDeps {
                key_settler: self.launch.key_settler.clone(),
                fs: self.launch.fs.clone(),
                tddy_data_dir: self.launch.tddy_data_dir.clone(),
                tab_target_shell: self.launch.tab_target_shell(),
                spawn_backend: self.launch.spawn_backend.clone(),
                agent_sockets: Arc::new(InstalledAgentSockets),
                asker: self
                    .launch
                    .askpass
                    .as_ref()
                    .map(|askers| askers.key.clone()),
                daemon_host_loading: self.launch.the_daemon_host_key_loading(),
                target_loading: self.launch.the_target_key_loading(),
            },
        }
        .settle(os_user, session_id, request)
        .await
    }
}

impl LaunchSessions {
    /// What settles a target session's SSH key for its agent's git, as the activity service asks
    /// (`#key-unlock` 7/7): this host, over every session it holds.
    pub fn own_session_ssh_keys(&self) -> SharedOwnSessionSshKeys {
        Arc::new(TargetSessionsSshKeys {
            launch: self.clone(),
        })
    }
}
