//! The daemon socket **per OS user** (`#agent-tools` 26/28, merged in 31/32): where a session
//! running as user X reaches this daemon — its hooks, `tddy-tools notify`, its tool calls, and the
//! host-session services (GitHub token, conversation spawning).
//!
//! **Where.** `<data dir>/run/<os user>/daemon.sock` ([`user_socket_path_for_user`]) when the daemon
//! binds it itself. Directory `0700`, socket `0600`, both owned by that user, so only that user (and
//! root) can connect.
//!
//! **Under `tddy-supervisor`** the daemon is an unprivileged child and cannot `chown` a socket to
//! somebody else. Every OS user `users.yaml` maps has their socket created by the root supervisor
//! and handed over, announced in `LISTEN_FDNAMES` as `user.<os user>`
//! ([`USER_SOCKET_FD_NAME_PREFIX`]); the daemon serves it where it is and derives no path of its own
//! ([`AgentToolSocketPlacement::Supervised`]). A user it was handed none for is **refused** — the
//! start fails naming `users.yaml` — rather than given a path that user cannot reach, whose every
//! report the hooks' fail-quiet contract would swallow.
//!
//! **An embedded host** (Tddy Desktop) is single-user and binds its socket under `$TMPDIR`, at a
//! path of its own instance ([`crate::next_embedded_socket_path`],
//! [`AgentToolSocketPlacement::Embedded`]) — another instance on the same data dir serves its own.
//! Bound the first time a session needs it, like a per-user socket, and bound afresh if its file
//! goes; the sockets of instances that are gone are cleared first.
//!
//! **What is served.** The daemon's finished RPC roster, installed once `runtime::build` has
//! assembled it ([`AgentToolSockets::install_roster`]) — the very handlers the UI reaches — plus
//! each [`UserScopedService`] for the socket's user.
//!
//! Lives here, not in `tddy-daemon`, because its consumers (`tddy-agent-launch`,
//! `tddy-session-split`) are below the daemon and cannot name it.

use std::collections::HashMap;
#[cfg(test)]
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{bail, Context};
use tddy_rpc::{MultiRpcService, ServiceEntry};
use tddy_stdio_contract::Framing;
use tokio::task::JoinHandle;

/// Longest socket path accepted: `sun_path` is 104 bytes on macOS (the smaller of the two; Linux's is
/// 108), NUL included. A macOS temporary directory alone spends ~65 of them, so this takes every
/// byte the platform allows rather than keeping a margin.
const MAX_SOCKET_PATH_BYTES: usize = 103;

/// Prefix of the `LISTEN_FDNAMES` entry of a mapped OS user's **one** daemon socket
/// (`#agent-tools` 31/32): `user.<os user>`, the only per-user name the supervisor hands over. The
/// supervisor's own spelling is
/// `tddy_supervisor_api::api::handover::USER_SOCKET_FD_NAME_PREFIX`, and a test pins the two.
pub const USER_SOCKET_FD_NAME_PREFIX: &str = "user.";

/// File name of a user's daemon socket inside their directory (`#agent-tools` 31/32).
pub const USER_SOCKET_FILE: &str = "daemon.sock";

/// `<data dir>/run/<os user>/daemon.sock` — where an **unsupervised** daemon binds `os_user`'s one
/// socket, serving both the host-session services and the agent-tool roster (`#agent-tools`
/// 31/32). A supervised daemon derives no path: it serves what it was handed. Refuses a user name
/// that is not one plain path segment, or a path too long for `AF_UNIX`.
pub fn user_socket_path_for_user(data_dir: &Path, os_user: &str) -> anyhow::Result<PathBuf> {
    let name_is_one_safe_segment = !os_user.is_empty()
        && !os_user.starts_with('.')
        && os_user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !name_is_one_safe_segment {
        bail!("OS user name {os_user:?} cannot name a socket directory");
    }
    let path = data_dir.join("run").join(os_user).join(USER_SOCKET_FILE);
    if path.as_os_str().len() > MAX_SOCKET_PATH_BYTES {
        bail!(
            "daemon socket path {} is too long for a unix socket ({} > {MAX_SOCKET_PATH_BYTES} \
             bytes); use a shorter data dir",
            path.display(),
            path.as_os_str().len()
        );
    }
    Ok(path)
}

pub use crate::agent_tool_sockets::bind::user_socket_fds;
use crate::agent_tool_sockets::bind::InheritedAgentToolSocket;

// The port lives in the kernel's interface (`tddy-daemon-kernel/api`); the roster that serves
// it per socket stays here, with the sockets themselves.
use tddy_daemon_kernel_api::api::AgentToolSocketBinder;
pub use tddy_daemon_kernel_api::api::UserScopedService;

use crate::agent_tool_sockets::bind::acquire_agent_tool_socket_on;
pub use crate::agent_tool_sockets::bind::{
    adopt_user_descriptors_on, adopt_user_sockets_from_environment,
};

/// Which agent-tool socket a session is told about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentToolSocketPlacement {
    /// One socket for the whole daemon, at a path of this instance's own
    /// ([`crate::next_embedded_socket_path`]) — an embedded host, which serves no HTTP and runs
    /// every session as its own user.
    Embedded,
    /// One socket per OS user, bound here or inherited from `tddy-supervisor` — a server daemon.
    PerOsUser,
    /// One socket per OS user, **only** as handed over by `tddy-supervisor` (`#agent-tools`
    /// 31/32): a supervised daemon derives and binds no socket path of its own, and a user it was
    /// handed none for is refused, naming `users.yaml`.
    Supervised,
}

struct BoundServer {
    path: PathBuf,
    file: ServedFile,
    task: JoinHandle<()>,
}

/// Whose file a server's socket is, which decides how the server tells it is still served.
#[derive(Debug, Clone, Copy)]
enum ServedFile {
    /// Bound by this daemon: still served while the file at the path is the one it bound — its
    /// `(dev, ino)`, to notice the file was replaced or removed — and this daemon's to remove.
    BoundHere { identity: (u64, u64) },
    /// Made by `tddy-supervisor`, inside the user's `0700` directory, which this daemon's account
    /// may not search: its path is never statted. Still served while its listener is; never
    /// removed here, and only the supervisor can make another.
    Handed,
}

impl BoundServer {
    /// Whether sessions told [`Self::path`] still reach this server.
    fn still_serves(&self, fs: &dyn tddy_fs_contract::Fs) -> bool {
        !self.task.is_finished() && self.file_is_still_its_own(fs)
    }

    /// Whether the file at [`Self::path`] is this server's: always for a handed socket, whose path
    /// this daemon may not stat; for one bound here, while it is the very file bound.
    fn file_is_still_its_own(&self, fs: &dyn tddy_fs_contract::Fs) -> bool {
        match self.file {
            ServedFile::Handed => true,
            ServedFile::BoundHere { identity } => fs
                .metadata(&self.path)
                .map(|meta| meta.dev.zip(meta.ino) == Some(identity))
                .unwrap_or(false),
        }
    }
}

impl Drop for BoundServer {
    /// A server outlives nothing: dropping the daemon's sockets closes the listener, so a daemon that
    /// starts over in the same process (or a test that does) finds no live peer on the path.
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// This daemon's agent-tool sockets: the per-OS-user ones it serves (bound lazily, or adopted from
/// the supervisor), or the one an embedded host serves.
pub struct AgentToolSockets {
    placement: AgentToolSocketPlacement,
    /// Speaks RPC over each accepted connection; chosen by the composition root.
    framing: Framing,
    /// The filesystem the sockets are bound, checked and removed through.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The daemon's finished roster; empty until [`Self::install_roster`]. Read at every accept, so
    /// a socket bound before the roster exists still serves it once it does.
    roster: Arc<std::sync::Mutex<Vec<ServiceEntry>>>,
    servers: std::sync::Mutex<HashMap<String, BoundServer>>,
    /// Sockets the supervisor created, by OS user: `Some` until first served, `None` after — the
    /// key stays so a user the supervisor serves is never bound by this daemon itself.
    inherited: std::sync::Mutex<HashMap<String, Option<InheritedAgentToolSocket>>>,
    /// Services served per user beside the roster, on that user's one socket (the host-session
    /// service, `#agent-tools` 31/32).
    user_scoped: Arc<std::sync::Mutex<Vec<Arc<dyn UserScopedService>>>>,
    /// The daemon's metrics, when the runtime built a registry — the calls the sockets serve are
    /// counted under the `agent` listener only then. Installed by the composition root.
    metrics: std::sync::OnceLock<Arc<dyn crate::metrics_api::MetricsRecorder>>,
}

impl AgentToolSockets {
    /// Sockets placed as `placement` on `fs`, serving no roster until [`Self::install_roster`].
    pub fn new(
        placement: AgentToolSocketPlacement,
        framing: Framing,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self {
            placement,
            framing,
            fs,
            roster: Arc::default(),
            servers: std::sync::Mutex::default(),
            inherited: std::sync::Mutex::default(),
            user_scoped: Arc::default(),
            metrics: std::sync::OnceLock::new(),
        }
    }

    /// Count the calls the sockets serve on the daemon's metrics, under the `agent` listener.
    /// Called by the composition root once, before any socket is served.
    pub fn install_metrics(&self, metrics: Arc<dyn crate::metrics_api::MetricsRecorder>) {
        let _ = self.metrics.set(metrics);
    }

    /// How this daemon's sessions are told where to report.
    pub fn placement(&self) -> AgentToolSocketPlacement {
        self.placement
    }

    /// Serve `entries` — the daemon's finished roster — on every socket, from now on. Called once by
    /// `runtime::build`, after the roster exists.
    pub fn install_roster(&self, entries: Vec<ServiceEntry>) {
        *self.roster.lock().expect("agent-tool roster lock") = entries;
    }

    /// Also serve `service`'s per-user entry on every user's socket, beside the roster, from now on
    /// (`#agent-tools` 31/32): how the host-session service and the agent-tool roster share one
    /// socket per user.
    pub fn install_user_scoped_service(&self, service: Arc<dyn UserScopedService>) {
        self.user_scoped
            .lock()
            .expect("user-scoped services lock")
            .push(service);
    }

    /// Serve these supervisor-created sockets for their users from now on (served on first use);
    /// a user with one is never bound by this daemon itself.
    pub fn adopt_inherited(&self, sockets: Vec<InheritedAgentToolSocket>) {
        let mut inherited = self.inherited.lock().expect("inherited sockets lock");
        for socket in sockets {
            inherited.insert(socket.os_user.clone(), Some(socket));
        }
    }

    /// Stop serving: close every socket this daemon bound and remove its file, as a daemon that
    /// exits leaves none. A socket the supervisor created is not this daemon's to remove — the
    /// supervisor keeps it, and its listener here is closed with the daemon; the daemon the
    /// supervisor starts next is handed it again. A later [`Self::ensure_bound`] binds afresh a
    /// socket this daemon bound.
    pub fn stop_serving(&self) {
        self.stop_serving_on(&*self.fs)
    }

    /// [`Self::stop_serving`] through the filesystem port.
    pub fn stop_serving_on(&self, fs: &dyn tddy_fs_contract::Fs) {
        let servers: Vec<BoundServer> = self
            .servers
            .lock()
            .expect("agent-tool servers lock")
            .drain()
            .map(|(_, server)| server)
            .collect();
        for server in servers {
            server.task.abort();
            let bound_here = matches!(server.file, ServedFile::BoundHere { .. });
            if bound_here && server.file_is_still_its_own(fs) {
                let _ = fs.remove_file(&server.path);
            }
        }
    }

    /// The path of `os_user`'s agent-tool socket, binding and serving it first if this daemon is not
    /// already. Refuses a user it cannot give an owner-only socket to — under the supervisor, a user
    /// not listed under `agent_tool_sockets:` — naming the setting to add.
    pub async fn ensure_bound(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf> {
        self.ensure_bound_on(&*self.fs, os_user, data_dir).await
    }

    /// [`Self::ensure_bound`] through the filesystem port.
    pub async fn ensure_bound_on(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        os_user: &str,
        data_dir: &Path,
    ) -> anyhow::Result<PathBuf> {
        self.ensure_bound_blocking_on(fs, os_user, data_dir)
    }

    /// [`Self::ensure_bound`] for a call site that is not `async` — a tool-server resolver, a
    /// synchronous plan. There is nothing to wait for: binding is a few filesystem calls, which is
    /// all `ensure_bound` does too. Must run inside a tokio runtime, which serves the socket.
    ///
    /// Safe on a runtime worker. The locks are `std` ones held for those calls alone — never across
    /// an `.await`, and never while waiting on another task — so a worker can wait here only for a
    /// bounded run of syscalls (`getpwnam`, `mkdir`, `bind`, `chown`, a `connect` to a socket file
    /// with no listener, which is refused at once). Only the first session of a user pays that; later
    /// ones `stat` the file this daemon bound — or, for a socket the supervisor handed over, whose
    /// path this daemon may not stat, look only at whether it is still served. `HostSessionSockets`
    /// does the same work on a worker.
    pub fn ensure_bound_blocking(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf> {
        self.ensure_bound_blocking_on(&*self.fs, os_user, data_dir)
    }

    /// [`Self::ensure_bound_blocking`] through the filesystem port.
    pub fn ensure_bound_blocking_on(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        os_user: &str,
        data_dir: &Path,
    ) -> anyhow::Result<PathBuf> {
        let mut servers = self.servers.lock().expect("agent-tool servers lock");
        if let Some(server) = servers.get(os_user) {
            if server.still_serves(fs) {
                return Ok(server.path.clone());
            }
        }
        // A server that stopped accepting, or whose file is gone or replaced, listens on nothing
        // anyone can reach — its socket is no longer at the path — so dropping it (which stops it)
        // cannot be mistaken for a live peer by the probe below, which looks at the path alone.
        servers.remove(os_user);
        let inherited = {
            let mut inherited = self.inherited.lock().expect("inherited sockets lock");
            inherited.get_mut(os_user).map(Option::take)
        };
        let (path, listener, bound_here) =
            acquire_agent_tool_socket_on(fs, os_user, data_dir, inherited, self.placement)?;
        let file = if bound_here {
            let meta = fs.metadata(&path).context("stat the bound socket")?;
            ServedFile::BoundHere {
                identity: meta
                    .dev
                    .zip(meta.ino)
                    .context("the bound socket has no file identity")?,
            }
        } else {
            ServedFile::Handed
        };
        let listener = tokio::net::UnixListener::from_std(listener)
            .context("hand the socket to the runtime")?;
        let task = tokio::spawn(serve(
            listener,
            os_user.to_string(),
            Arc::clone(&self.roster),
            Arc::clone(&self.user_scoped),
            self.metrics.get().cloned(),
            Arc::clone(&self.framing),
        ));
        servers.insert(
            os_user.to_string(),
            BoundServer {
                path: path.clone(),
                file,
                task,
            },
        );
        log::info!(
            target: "tddy_daemon_kernel::agent_tool_sockets",
            "agent-tool socket for {os_user} listening at {}",
            path.display()
        );
        Ok(path)
    }
}

impl AgentToolSocketBinder for AgentToolSockets {
    fn ensure_bound_blocking(&self, os_user: &str, data_dir: &Path) -> anyhow::Result<PathBuf> {
        AgentToolSockets::ensure_bound_blocking(self, os_user, data_dir)
    }
}

impl Drop for AgentToolSockets {
    /// Sockets nobody holds any more are served by nobody: their files go with them, so no session
    /// is later pointed at a dead peer.
    fn drop(&mut self) {
        self.stop_serving();
    }
}

/// Accept every connection for the daemon's lifetime; each gets its own endpoint over the roster as
/// it stands then. One connection per caller: a dispatch sharing a connection with a long-lived
/// server stream would interleave with frames it does not read.
async fn serve(
    listener: tokio::net::UnixListener,
    owner: String,
    roster: Arc<std::sync::Mutex<Vec<ServiceEntry>>>,
    user_scoped: Arc<std::sync::Mutex<Vec<Arc<dyn UserScopedService>>>>,
    metrics: Option<Arc<dyn crate::metrics_api::MetricsRecorder>>,
    framing: Framing,
) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                log::warn!(
                    target: "tddy_daemon_kernel::agent_tool_sockets",
                    "agent-tool socket for {owner}: accept failed and it is no longer served; one \
                     this daemon bound is bound again by the next session that needs it, one \
                     tddy-supervisor made only once tddy-supervisor restarts: {e}"
                );
                return;
            }
        };
        let mut entries: Vec<ServiceEntry> = roster
            .lock()
            .expect("agent-tool roster lock")
            .iter()
            .map(|e| ServiceEntry {
                name: e.name,
                service: Arc::clone(&e.service),
            })
            .collect();
        entries.extend(
            user_scoped
                .lock()
                .expect("user-scoped services lock")
                .iter()
                .map(|service| service.entry_for(&owner)),
        );
        let (reader, writer) = tokio::io::split(stream);
        // Instrumented when the runtime built a registry, so the calls an agent makes over this
        // socket are counted under the `agent` listener.
        let multi = MultiRpcService::new(entries);
        let dispatch: Arc<dyn tddy_rpc::RpcService> = match &metrics {
            Some(metrics) => {
                let recorder = Arc::clone(metrics) as Arc<dyn tddy_rpc::RpcCallRecorder>;
                Arc::new(tddy_rpc::InstrumentedRpcService::new(
                    multi,
                    recorder,
                    tddy_rpc::listeners::AGENT_SOCKET,
                ))
            }
            None => Arc::new(multi),
        };
        let connection = framing.open(
            Box::new(reader),
            Box::new(writer),
            dispatch,
            tddy_rpc::RequestTransport::UnixSocket,
        );
        tokio::spawn(connection.run);
    }
}

pub(crate) mod bind;
#[cfg(test)]
#[path = "agent_tool_sockets_tests.rs"]
mod tests;
