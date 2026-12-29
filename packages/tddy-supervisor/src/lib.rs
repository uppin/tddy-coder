//! `tddy-supervisor` — a small root-run process that keeps the privileged surface of the tddy
//! stack out of `tddy-daemon`.
//!
//! It does two jobs:
//!
//! 1. **Mini-init.** It starts the services declared in its root-owned config (`tddy-daemon`
//!    first among them), drops to their declared unprivileged user, reaps them, restarts them
//!    with backoff, and shuts them down on `SIGTERM`.
//! 2. **Privileged broker.** It serves a narrow RPC surface on a unix socket for the four
//!    operations that genuinely need privilege — controlling declared services, cgroup v2 scope
//!    lifecycle, spawning sessions as other OS users, and sandbox namespace/mount setup — with
//!    every request authorized by peer credentials and validated against root-owned policy.
//!
//! Design and the reasoning behind the ordering contract: `docs/architecture.md` in this package; product-level behaviour in `docs/ft/supervisor/tddy-supervisor.md`.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::signal::unix::{signal, SignalKind};

pub mod proto {
    /// `SupervisorService`: the privileged surface served on the root-owned unix socket. RpcService
    /// flavor only — it rides tddy-rpc's frame codec over AF_UNIX, never gRPC.
    #[allow(unused_imports, unused_variables)]
    pub mod supervisor {
        include!(concat!(env!("OUT_DIR"), "/supervisor.rs"));
    }
}

pub mod authz;
pub mod cgroup_broker;
pub mod client;
pub mod config;
pub mod error;
mod handover;
pub mod host_socket;
mod host_socket_config;
pub mod policy;
pub mod protocol;
pub mod pty_broker;
pub mod reaper;
pub mod relay;
pub mod request;
pub mod restart;
pub mod server;
pub mod service;
pub mod services;
pub mod signals;
pub mod socket;
pub mod spawn_broker;
mod stdio_framing;
mod streamed;
pub mod supervisor;
pub mod user_sockets;
pub mod users_file;
pub mod users_watch;

#[cfg(test)]
mod test_util;

pub use crate::config::spawn_policy::{ExecRoot, SpawnPolicy};
pub use crate::config::users::UsersConfig;
pub use authz::{Authorizer, PeerIdentity};
pub use cgroup_broker::CgroupBroker;
pub use client::SupervisorClient;
pub use config::{
    CgroupPolicy, HostSocket, ManagedService, RestartPolicy, SocketConfig, SupervisorConfig,
};
pub use error::{ConfigError, SupervisorError};
pub use request::{
    AppliedLimits, CreateScopeRequest, RequestedLimits, SandboxMount, ScopeHandle, SessionState,
    SessionStatus, SpawnPtyRequest, SpawnRelayedRequest, SpawnSandboxRequest, SpawnSessionRequest,
    SpawnedProcess,
};
pub use restart::{BackoffState, RestartDecision};
pub use service::{ServiceState, ServiceStatus};
pub use services::{ExitOutcome, ServiceRuntime};
pub use socket::{
    user_socket_fd_name, SocketSource, MAX_HANDED_OVER_LISTENERS, SD_LISTEN_FDS_START,
    SERVICE_SOCKET_FD_NAME, USER_SOCKET_FD_NAME_PREFIX,
};
pub use stdio_framing::{
    install_stdio_framing, stdio_framing, NoStdioFraming, StdioFramingAlreadyInstalled,
};
pub use supervisor::Supervisor;

/// Run the supervisor through `fs`: load config, start declared services, serve the privileged
/// socket, and return once a shutdown signal has been handled.
pub async fn run_on(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    config_path: &Path,
) -> anyhow::Result<()> {
    let config = Arc::new(
        config::SupervisorConfig::load_on(&*fs, config_path)
            .map_err(|error| anyhow::anyhow!("{}: {error}", config_path.display()))?,
    );
    // A supervisor that cannot speak on its socket refuses to start at all.
    let framing = crate::stdio_framing()?;

    // Signal streams first: a service that dies the instant it is exec'd would otherwise raise its
    // `SIGCHLD` before anything was listening for it, and the supervisor would wait forever for a
    // notification it had already missed.
    let child_exited = signal(SignalKind::child())?;
    let terminate = signal(SignalKind::terminate())?;
    let interrupt = signal(SignalKind::interrupt())?;

    // Every fork in the process goes through this one thread, and it must outlive every child it
    // creates — see `spawn_broker::fork_broker::ForkBroker`.
    let forks = Arc::new(crate::spawn_broker::fork_broker::ForkBroker::start()?);
    let supervisor = Supervisor::new(std::sync::Arc::clone(&fs), &config, Arc::clone(&forks))?;
    let cgroups = CgroupBroker::new_on(
        std::sync::Arc::clone(&fs),
        cgroup_broker::resolve_cgroup_base_on(&*fs, &config.cgroup)?,
        config.cgroup.clone(),
    );
    // Before any child exists, and before the first scope is asked for. The supervisor has to leave
    // the cgroup it carves scopes out of before cgroup v2 will let it delegate controllers there, and
    // a child forked afterwards is created in the leaf the supervisor moved into rather than in the
    // base — which is what keeps the base free of processes for the rest of the run.
    cgroups.prepare_delegated_subtree(std::process::id())?;
    let surface = Arc::new(server::PrivilegedSurface::new(
        Arc::clone(&config),
        Arc::clone(&supervisor),
        cgroups,
    ));

    // Bind before the first service starts. The socket appearing is what tells the rest of the
    // host that this supervisor is up, and binding first means a failure to bind cannot leave
    // orphaned services behind.
    let listener = crate::server::listener::bind_privileged_listener_on(&*fs, &config.socket)?;

    let (reaper, _users_watch) = start_reaper_and_users_watch(child_exited, &supervisor)?;

    supervisor.start_declared_services().await;
    let server = tokio::spawn(crate::server::listener::serve(
        listener,
        Arc::clone(&surface),
        framing,
    ));

    wait_for_shutdown_and_stop(config, terminate, interrupt, supervisor, reaper, server).await;
    Ok(())
}

fn start_reaper_and_users_watch(
    mut child_exited: tokio::signal::unix::Signal,
    supervisor: &Arc<Supervisor>,
) -> anyhow::Result<(
    tokio::task::JoinHandle<()>,
    Option<crate::users_watch::UsersWatch>,
)> {
    let reaper = tokio::spawn({
        let supervisor = Arc::clone(supervisor);
        async move {
            while child_exited.recv().await.is_some() {
                supervisor.reap().await;
            }
        }
    });
    // Watch users.yaml before the first service starts, so a save during startup is not missed:
    // a valid edit rebuilds the per-user sockets and restarts the services that serve users, an
    // invalid one is refused and the running mapping kept.
    struct SupervisorUsersSink {
        supervisor: Arc<Supervisor>,
        handle: tokio::runtime::Handle,
        // One change applied at a time, in the order they were saved: two overlapping applies
        // would each stop and start the same service.
        applying: Arc<tokio::sync::Mutex<()>>,
    }
    impl crate::users_watch::UsersWatchSink for SupervisorUsersSink {
        fn changed(&self, next: &crate::users_file::UsersFile) {
            let supervisor = Arc::clone(&self.supervisor);
            let applying = Arc::clone(&self.applying);
            let next = next.clone();
            self.handle.spawn(async move {
                let _one_at_a_time = applying.lock().await;
                if let Err(error) = supervisor.apply_users_change(&next).await {
                    log::error!(
                        target: "tddy_supervisor",
                        "could not apply a users.yaml change: {error:#}"
                    );
                }
            });
        }
        fn refused(&self, why: &ConfigError) {
            log::warn!(
                target: "tddy_supervisor",
                "refusing a users.yaml edit, keeping the running mapping: {why}"
            );
        }
    }
    let _users_watch = match supervisor.users_config().map(|users| users.file.clone()) {
        Some(users_file) => Some(crate::users_watch::UsersWatch::spawn(
            std::sync::Arc::clone(&supervisor.fs),
            &users_file,
            supervisor.current_users(),
            Arc::new(SupervisorUsersSink {
                supervisor: Arc::clone(supervisor),
                handle: tokio::runtime::Handle::current(),
                applying: Arc::new(tokio::sync::Mutex::new(())),
            }),
        )?),
        None => None,
    };
    Ok((reaper, _users_watch))
}

async fn wait_for_shutdown_and_stop(
    config: Arc<SupervisorConfig>,
    mut terminate: tokio::signal::unix::Signal,
    mut interrupt: tokio::signal::unix::Signal,
    supervisor: Arc<Supervisor>,
    reaper: tokio::task::JoinHandle<()>,
    server: tokio::task::JoinHandle<()>,
) {
    tokio::select! {
        _ = terminate.recv() => log::info!(target: "tddy_supervisor", "SIGTERM received"),
        _ = interrupt.recv() => log::info!(target: "tddy_supervisor", "SIGINT received"),
    }

    // Stop accepting first: a request that arrived mid-shutdown could only ask for work on
    // processes that are already being torn down.
    server.abort();
    supervisor
        .shutdown(Duration::from_secs(config.shutdown_grace_secs))
        .await;
    reaper.abort();
}
