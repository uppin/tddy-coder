//! The host-session socket: one long-lived unix socket **per OS user**, bound by the daemon, over
//! which that user's `tddy-coder` tool sessions reach the daemon (`spawn_conversation`,
//! `github_token`).
//!
//! **Where.** `<data dir>/run/<os user>/host.sock`. The data dir is the daemon's configured one
//! (the base `sessions_base_for_user` resolves), not a temp dir. Nested under a *session's* own
//! directory it would overflow `AF_UNIX`'s ~104-byte path limit on a real checkout path — the same
//! overflow the embedded agent-tool socket avoids by living under `$TMPDIR` — so the per-user directory is the
//! deepest this can safely go, and a path that still does not fit is refused with that reason.
//!
//! **Who can reach it.** (Bound by `tddy_daemon_kernel::owner_socket::bind_owner_only`, which the
//! agent-tool socket shares.) The directory is `0o700` and the socket `0o600`, both owned by the OS user
//! the sessions run as — a `chown` this process is not privileged to make **refuses the bind**
//! rather than widening anything (the rule `write_agent_def_file` follows for the agent def). There
//! is never a window with wider permissions: the directory is narrowed to `0o700` *before* the
//! socket is created inside it, so whatever mode the socket is born with, nobody else can reach it;
//! ownership moves last, directory after socket.
//!
//! **Under `tddy-supervisor`** the daemon is unprivileged and cannot make that `chown`. Every OS
//! user `users.yaml` maps gets one daemon socket created by the root supervisor and handed over;
//! this registry is served on it ([`HostSessionSockets::serve_on`], `#agent-tools` 31/32), so the
//! daemon binds no host socket of its own there. A user it was handed none for is refused, naming
//! `users.yaml`.
//!
//! **Lifetime.** Bound lazily by the first session that needs it, kept for the daemon's lifetime and
//! bound again by the next session after a restart. A stale file a dead daemon left is replaced only
//! after checking it is a socket, ours (or the target user's), and that nothing listens on it; a
//! socket something *is* listening on is never taken over.
//!
//! **Authentication.** The socket's filesystem permissions. Every request names its session, and
//! [`HostSessionService`] refuses an unknown session or one registered for a different OS user.

use crate::tool_process_tab::EndedFlag;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context};
use tddy_host_service::host_session_service::{
    HostSessionRegistry, HostSessionService, SessionProbe,
};
use tokio::task::JoinHandle;

/// Longest socket path accepted. `sun_path` is 104 bytes on macOS and 108 on Linux, NUL included.
const MAX_SOCKET_PATH_BYTES: usize = 100;

/// Directory (under the data dir) holding one subdirectory per OS user.
const RUN_DIR: &str = "run";
const SOCKET_FILE: &str = "host.sock";

/// `<data dir>/run/<os user>/host.sock`, or why there can be none.
pub(crate) fn host_session_socket_path(data_dir: &Path, os_user: &str) -> anyhow::Result<PathBuf> {
    let name_is_one_safe_segment = !os_user.is_empty()
        && !os_user.starts_with('.')
        && os_user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !name_is_one_safe_segment {
        bail!("OS user name {os_user:?} cannot name a socket directory");
    }
    let path = data_dir.join(RUN_DIR).join(os_user).join(SOCKET_FILE);
    if path.as_os_str().len() > MAX_SOCKET_PATH_BYTES {
        bail!(
            "host-session socket path {} is too long for a unix socket ({} > {MAX_SOCKET_PATH_BYTES} \
             bytes); use a shorter data dir",
            path.display(),
            path.as_os_str().len()
        );
    }
    Ok(path)
}

struct BoundServer {
    path: PathBuf,
    /// `(dev, ino)` of the socket this server bound, to notice the file was replaced or removed.
    identity: (u64, u64),
    task: JoinHandle<()>,
}

impl Drop for BoundServer {
    /// A server outlives nothing: dropping the daemon's sockets closes the listener, so a daemon that
    /// starts over in the same process (or a test that does) finds no live peer on the path.
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// How often a registered session's process is looked at to see whether it is still running.
const DEFAULT_STOP_WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);

/// The daemon's per-OS-user host-session socket servers and the sessions they answer.
pub struct HostSessionSockets {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    /// Speaks RPC over each accepted connection; chosen by the composition root.
    framing: tddy_stdio_contract::Framing,
    registry: Arc<HostSessionRegistry>,
    servers: tokio::sync::Mutex<HashMap<String, BoundServer>>,
    stop_watch_interval: std::time::Duration,
    /// The merged per-user daemon sockets to serve on instead, once [`Self::serve_on`] is called.
    user_sockets:
        std::sync::Mutex<Option<Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>>>,
    /// The probe each user's service answers with, set when that user's socket is bound.
    probes: Arc<std::sync::Mutex<HashMap<String, SessionProbe>>>,
}

impl HostSessionSockets {
    /// Sockets speaking `framing`, reading and writing through `fs`, at the default stop-watch
    /// interval.
    pub fn new(
        framing: tddy_stdio_contract::Framing,
        fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self::with_stop_watch_interval(framing, fs, DEFAULT_STOP_WATCH_INTERVAL)
    }

    /// Sockets whose registered sessions' processes are looked at every `stop_watch_interval`.
    pub fn with_stop_watch_interval(
        framing: tddy_stdio_contract::Framing,
        fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
        stop_watch_interval: std::time::Duration,
    ) -> Self {
        Self {
            fs: fs.clone(),
            framing,
            registry: Arc::default(),
            servers: tokio::sync::Mutex::default(),
            stop_watch_interval,
            user_sockets: std::sync::Mutex::new(None),
            probes: Arc::new(std::sync::Mutex::new(HashMap::new())),
        }
    }

    /// Stop answering `session_id` once `pid` — the process it was just started or resumed as — is
    /// gone, so the daemon stops holding the start's session token for a session that is not running.
    ///
    /// The registered session records `pid`; a later registration of the same id (a resume) replaces
    /// it, and then this watch ends without touching the newer registration. The watch also ends when
    /// the session is deleted. The process's end is what its spawn backend reported (`ended`), not a
    /// probe of `pid`: a pid the OS has reissued would read as still running.
    pub(crate) fn watch_until_stopped(&self, session_id: &str, pid: u32, ended: EndedFlag) {
        if !self.registry.attach_process(session_id, pid) {
            return;
        }
        let registry = Arc::clone(&self.registry);
        let interval = self.stop_watch_interval;
        let session_id = session_id.to_string();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                if registry.process_of(&session_id) != Some(pid) {
                    return;
                }
                if ended.load(std::sync::atomic::Ordering::SeqCst) {
                    if registry.unregister_stopped(&session_id, pid) {
                        log::info!(
                            target: "tddy_daemon::connection_service",
                            "session {session_id}: its process {pid} has stopped; no longer answered \
                             on its host-session socket until resumed"
                        );
                    }
                    return;
                }
            }
        });
    }

    /// Serve the host-session service on `user_sockets`' one socket per OS user instead of binding
    /// sockets of its own (`#agent-tools` 31/32): registers itself there as a
    /// [`UserScopedService`](tddy_daemon_kernel::agent_tool_sockets::UserScopedService), and from
    /// then on [`Self::ensure_bound`] answers that socket's path.
    pub fn serve_on(
        &self,
        user_sockets: Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets>,
    ) {
        user_sockets.install_user_scoped_service(Arc::new(HostSessionUserService {
            registry: Arc::clone(&self.registry),
            probes: Arc::clone(&self.probes),
        }));
        *self.user_sockets.lock().expect("user sockets lock") = Some(user_sockets);
    }

    /// The sessions answered on these sockets: registered at a session's start or resume, removed
    /// when it is deleted.
    pub fn registry(&self) -> &Arc<HostSessionRegistry> {
        &self.registry
    }

    /// The path of `os_user`'s socket, binding and serving it first if this daemon is not already.
    pub async fn ensure_bound(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf> {
        // On the merged socket there is nothing of our own to bind: the user's one daemon socket
        // is bound there, and this registry is served on it as its user-scoped service.
        let merged = self.user_sockets.lock().expect("user sockets lock").clone();
        if let Some(user_sockets) = merged {
            self.probes
                .lock()
                .expect("session probes lock")
                .insert(os_user.to_string(), session_probe(&self.fs, data_dir));
            return user_sockets.ensure_bound(os_user, data_dir).await;
        }
        let mut servers = self.servers.lock().await;
        if let Some(server) = servers.get(os_user) {
            let intact = !server.task.is_finished()
                && self
                    .fs
                    .metadata(&server.path)
                    .map(|m| (m.dev, m.ino) == (Some(server.identity.0), Some(server.identity.1)))
                    .unwrap_or(false);
            if intact {
                return Ok(server.path.clone());
            }
        }
        // A server whose file is gone or replaced listens on nothing anyone can reach; stop it so
        // the probe below does not mistake it for a live peer.
        drop_stale_server(os_user, &mut servers).await;
        let path = host_session_socket_path(data_dir, os_user)?;
        let listener = tddy_daemon_kernel::owner_socket::bind_owner_only_on(
            &*self.fs,
            &path,
            os_user,
            tddy_daemon_kernel::owner_socket::OwnerSocketKind::HOST_SESSION,
        )?;
        let meta = self.fs.metadata(&path).context("stat the bound socket")?;
        let listener = tokio::net::UnixListener::from_std(listener)
            .context("hand the socket to the runtime")?;
        let registry = Arc::clone(&self.registry);
        let owner = os_user.to_string();
        let exists = session_probe(&self.fs, data_dir);
        let framing = Arc::clone(&self.framing);
        let task = tokio::spawn(serve(listener, owner, registry, exists, framing));
        servers.insert(
            os_user.to_string(),
            BoundServer {
                path: path.clone(),
                identity: (meta.dev.unwrap_or(0), meta.ino.unwrap_or(0)),
                task,
            },
        );
        log::info!(
            target: "tddy_daemon::connection_service",
            "host-session socket for {os_user} listening at {}",
            path.display()
        );
        Ok(path)
    }
}

async fn drop_stale_server(
    os_user: &str,
    servers: &mut tokio::sync::MutexGuard<'_, HashMap<String, BoundServer>>,
) {
    if let Some(mut stale) = servers.remove(os_user) {
        stale.task.abort();
        let _ = (&mut stale.task).await;
    }
}

/// This registry as a service on a user's one daemon socket: a [`HostSessionService`] for that
/// user, answering with the probe recorded when their socket was bound.
struct HostSessionUserService {
    registry: Arc<HostSessionRegistry>,
    probes: Arc<std::sync::Mutex<HashMap<String, SessionProbe>>>,
}

impl tddy_daemon_kernel::agent_tool_sockets::UserScopedService for HostSessionUserService {
    fn entry_for(&self, os_user: &str) -> tddy_rpc::ServiceEntry {
        let mut service = HostSessionService::new(os_user, Arc::clone(&self.registry));
        if let Some(probe) = self
            .probes
            .lock()
            .expect("session probes lock")
            .get(os_user)
        {
            service = service.with_session_probe(Arc::clone(probe));
        }
        tddy_rpc::ServiceEntry {
            name: tddy_host_service::host_session_service::HOST_SESSION_SERVICE,
            service: Arc::new(service),
        }
    }
}

/// Accept every connection for the daemon's lifetime; each gets its own endpoint over the service
/// for this socket's owner.
async fn serve(
    listener: tokio::net::UnixListener,
    owner: String,
    registry: Arc<HostSessionRegistry>,
    exists: SessionProbe,
    framing: tddy_stdio_contract::Framing,
) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                log::warn!(
                    target: "tddy_daemon::connection_service",
                    "host-session socket for {owner}: accept failed, it will be bound again by the \
                     next session that needs it: {e}"
                );
                return;
            }
        };
        let service = HostSessionService::new(&owner, Arc::clone(&registry))
            .with_session_probe(Arc::clone(&exists));
        let (reader, writer) = tokio::io::split(stream);
        let connection = framing.open(
            Box::new(reader),
            Box::new(writer),
            Arc::new(service),
            tddy_rpc::RequestTransport::UnixSocket,
        );
        tokio::spawn(connection.run);
    }
}

/// Whether a session exists on disk — durable state under the daemon's data dir — for the OS user a
/// socket belongs to. The id is validated as one path segment first: it comes from a request.
fn session_probe(fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>, data_dir: &Path) -> SessionProbe {
    let data_dir = data_dir.to_path_buf();
    let fs = fs.clone();
    Arc::new(move |os_user, session_id| {
        if tddy_core::session_lifecycle::validate_session_id_segment(session_id).is_err() {
            return false;
        }
        let Some(base) =
            tddy_daemon_kernel::user_paths::sessions_base_for_user(os_user, Some(&data_dir))
        else {
            return false;
        };
        tddy_core::read_session_metadata_on(
            &*fs,
            &tddy_core::session_lifecycle::unified_session_dir_path(&base, session_id),
        )
        .is_ok()
    })
}
