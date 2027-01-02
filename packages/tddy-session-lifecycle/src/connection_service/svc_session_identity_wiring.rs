use crate::connection_service::session_acting_identity::SessionAccountAccess;
use crate::connection_service::session_acting_identity::SessionIdentity;
use tddy_host_service_api::api::agent_sockets::AgentSocketResolver as _;
use tddy_projects::project_storage::ProjectData;
use tddy_session_split::service_util::InstalledAgentSockets;

impl super::DaemonSessionHost {
    /// This host's row of `project_id`, or `None` — logged — when it cannot be read.
    pub(crate) fn project_row(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
    ) -> Option<ProjectData> {
        // A client-supplied checkout belongs to no project; there is nothing to read and nothing
        // wrong, so it is not a refusal worth a warning.
        if project_id.trim().is_empty() {
            return None;
        }
        match super::service_util::find_registered_project(
            &*self.project_store(),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            os_user,
            project_id,
        ) {
            Ok((_, project)) => Some(project),
            Err(status) => {
                log::warn!(
                    target: "tddy_daemon::connection_service",
                    "session {session_id} has no account identity: its project could not be \
                     read: {}",
                    status.message()
                );
                None
            }
        }
    }

    /// What the session's vault reads go through: this daemon's vaults, how a session token names
    /// its owner, and the token the session was started with — plus what a running session
    /// settles its owner's locked vault with (`#vault-prompt` 5/5), so the agent's `github-token`
    /// asks and waits instead of repeating the start's refusal.
    pub(crate) fn session_account_access(&self, session_token: &str) -> SessionAccountAccess {
        let access = SessionAccountAccess::new(
            &self.fs,
            self.credential_vaults(),
            self.user_resolver(),
            session_token,
        )
        .with_github_cli(self.github_cli.clone())
        .with_host_user_probe(self.account_identity_probe());
        match self.session_vault_settle() {
            Some(settle) => access.with_vault_settle(settle),
            None => access,
        }
    }

    /// What reads the vault of `subject`, the GitHub user a session token resolved to.
    pub(crate) fn subject_account_access(&self, subject: &str) -> SessionAccountAccess {
        SessionAccountAccess::for_subject(&self.fs, self.credential_vaults(), subject)
            .with_github_cli(self.github_cli.clone())
            .with_host_user_probe(self.account_identity_probe())
    }

    /// The identity a session of `project_id` is launched with: its commit pairs, the handler
    /// that answers its tools' `github-token`, and the handler that answers its agent's
    /// `ssh-key` request — from the source the session was started with (its recorded
    /// `github-source.yaml`) or, with none, this host's row of the project as it stands now. A
    /// project that cannot be read — logged — yields neither token handler; the ssh-key handler
    /// depends on this host alone, so it is attached however the project resolved.
    pub(crate) fn session_identity(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
        session_token: &str,
    ) -> SessionIdentity {
        let project = self.project_row(os_user, session_id, project_id);
        let access = self.session_account_access(session_token);
        let mut identity = match tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        ) {
            Some(sessions_base) => access.session_identity_in(
                &*self.fs,
                session_id,
                os_user,
                &tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id),
                project.as_ref(),
            ),
            None => {
                log::warn!(
                    target: "tddy_daemon::connection_service",
                    "session {session_id} has no account identity: could not resolve sessions path"
                );
                access.project_session_identity(session_id, None)
            }
        };
        identity.ssh_key = self.session_ssh_key_handler(os_user, session_id, session_token);
        identity
    }

    /// The handler that answers this session's agent's `ssh-key` requests by settling the key as
    /// its OS user (`#key-unlock` 4/7), or `None` — logged — when this host cannot build one:
    /// nobody owns the session's token, or this daemon has no askpass endpoint to ask through.
    /// Everything else the handler needs is on `self`, which is why it is built here and not
    /// inside `SessionAccountAccess`.
    fn session_ssh_key_handler(
        &self,
        os_user: &str,
        session_id: &str,
        session_token: &str,
    ) -> Option<std::sync::Arc<dyn tddy_core::toolcall::SshKeyHandler>> {
        let Some(owner) = (self.user_resolver)(session_token) else {
            log::warn!(
                target: "tddy_daemon::connection_service",
                "session {session_id} gets no ssh-key handler: its session token names no owner \
                 to ask"
            );
            return None;
        };
        let Some(asker) = self
            .installs
            .askpass
            .as_ref()
            .map(|askers| askers.key.clone())
        else {
            log::warn!(
                target: "tddy_daemon::connection_service",
                "session {session_id} gets no ssh-key handler: this host has no askpass endpoint \
                 to ask through"
            );
            return None;
        };
        // `Ok(None)` and `Err` alike leave the handler without a socket: the settle then refuses
        // readably naming the machine, rather than the session starting without a handler.
        let agent_socket = match InstalledAgentSockets.socket_for(os_user) {
            Ok(socket) => socket,
            Err(error) => {
                log::warn!(
                    target: "tddy_daemon::connection_service",
                    "session {session_id}'s ssh-key handler gets no agent socket for \
                     {os_user}: {error}"
                );
                None
            }
        };
        Some(std::sync::Arc::new(
            tddy_agent_launch::session_ssh_key::SessionSshKeyHandler {
                key_settler: self.key_settler(),
                fs: std::sync::Arc::clone(&self.fs),
                owner,
                os_user: os_user.to_string(),
                session_id: session_id.to_string(),
                backend: self.spawn_backend(),
                agent_socket,
                asker,
                loading: tddy_ssh_key_api::api::KeyLoading {
                    lifetime: tddy_ssh_key_api::api::KeyLifetime::from_config_seconds(
                        self.config()
                            .ssh_keys
                            .as_ref()
                            .and_then(|keys| keys.agent_lifetime_seconds),
                    ),
                    site: tddy_ssh_key_api::api::KeySite::DaemonHost {
                        askpass: tddy_agent_launch::clone_ssh_env::resolve_askpass_path(),
                    },
                },
            },
        ))
    }
}
