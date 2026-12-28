//! `tddy-daemon` endpoint — wiring, configuration, and transport only.

pub mod account_linking;
pub mod coder_credential_source;
pub mod coder_deployment_probe;
pub mod coder_workspace_source;
pub mod common_room_key_directory;
pub mod config;
pub mod credential_sync;
pub mod daemon_config_service;
pub mod daemon_settings;
pub mod host_roster_wiring;
/// Lazy spawn, supervision, restart and idle stop of the `tddy-index-daemon` process this daemon
/// manages — see [`index_daemon::IndexDaemonRegistry`].
pub mod index_daemon;
mod index_daemon_body;
pub mod livekit_host_ports;
pub mod local_socket_server;
pub mod metrics_grpc;
pub mod provider_model_probe;
pub mod provider_route_support;
pub mod runtime;
pub mod server;
pub mod startup;

// The key gate the daemon-run git settles its SSH key through (`#key-unlock` 5/7): built by
// `runtime::mount_host` and reached by its acceptance suite. It lives here because
// `tddy-worktree-service`, the port's owner, must stay below `tddy-spawn`, whose OS-user shell
// the gate settles keys over — and this crate already depends on both.
pub use runtime::{AgentSocketFor, SettlingGitKeyGate};
