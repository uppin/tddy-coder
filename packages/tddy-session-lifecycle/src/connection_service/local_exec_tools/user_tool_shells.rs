//! Choosing whether an unsandboxed host-worktree exec tool may run inside the daemon process or
//! must be routed through a user-scoped [`RemoteShell`].
//!
//! On a supervised host (`SpawnBackendChoice::Supervisor`), the daemon runs under an unprivileged
//! service account (`tddy`) that is not the session's OS user. Running `Shell`, `Read`, `Write`
//! or search tools inside the daemon would execute agent commands as the service account that owns
//! the daemon's data directory. Every cross-user tool call therefore runs through [`OsUserShell`],
//! and any ambiguity in the user's identity fails closed instead of falling back to in-process
//! execution.

use std::sync::Arc;

use tddy_remote_shell::RemoteShell;
use tddy_spawn::os_user_shell::OsUserShell;
use tddy_spawn::supervisor_client::SpawnBackendChoice;

/// Resolves the [`RemoteShell`] that executes host-worktree exec tools for `os_user`.
///
/// - `Ok(None)`: tools may run in-process (unsupervised host, or `os_user` is this process's user).
/// - `Ok(Some(shell))`: tools must run through `shell`.
/// - `Err(reason)`: fail closed — refuse the tool rather than running it as the daemon user.
pub(crate) trait UserToolShells: Send + Sync {
    /// The filesystem port the shells' own program lookups run through.
    fn fs(&self) -> std::sync::Arc<dyn tddy_fs_contract::Fs>;

    fn shell_for(&self, os_user: &str) -> Result<Option<Arc<dyn RemoteShell>>, String>;
}

/// Production [`UserToolShells`] driven by the daemon's [`SpawnBackendChoice`].
pub(crate) struct BackendUserToolShells {
    backend: SpawnBackendChoice,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl BackendUserToolShells {
    #[must_use]
    pub(crate) fn new(
        backend: SpawnBackendChoice,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self { backend, fs }
    }
}

impl UserToolShells for BackendUserToolShells {
    fn fs(&self) -> std::sync::Arc<dyn tddy_fs_contract::Fs> {
        std::sync::Arc::clone(&self.fs)
    }

    fn shell_for(&self, os_user: &str) -> Result<Option<Arc<dyn RemoteShell>>, String> {
        match &self.backend {
            SpawnBackendChoice::ForkedWorker => Ok(None),
            SpawnBackendChoice::Supervisor { .. } => {
                let user = os_user.trim();
                if user.is_empty() {
                    return Err(
                        "supervised host requires a mapped OS user; refusing to run workspace \
                         tools as the daemon user"
                            .to_string(),
                    );
                }
                #[cfg(unix)]
                {
                    let account = tddy_daemon_kernel::privilege_drop::resolve_target_account(user)
                        .map_err(|err| {
                            format!(
                                "cannot resolve OS user {user:?} on supervised host ({err}); \
                                 refusing to run workspace tools as the daemon user"
                            )
                        })?;
                    if account.is_this_process() {
                        return Ok(None);
                    }
                    let mut shell = OsUserShell::new(
                        user,
                        self.backend.clone(),
                        std::sync::Arc::clone(&self.fs),
                    );
                    if let Some(socket) =
                        tddy_session_split::service_util::git_remote_ssh_env_for(user)
                            .agent_socket()
                    {
                        shell = shell.with_agent_socket(socket.to_path_buf());
                    }
                    Ok(Some(Arc::new(shell)))
                }
                #[cfg(not(unix))]
                {
                    let _ = user;
                    Err(
                        "supervised cross-user workspace tool execution is only supported on Unix"
                            .to_string(),
                    )
                }
            }
        }
    }
}
