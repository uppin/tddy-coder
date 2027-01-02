//! The hosts a daemon knows: the durable registry, each host's tooling probe, its telemetry, the
//! prompts it raises and the ssh keys it can be given — served as `host.HostService`.
//!
//! Split out of `the pre-unbundle monolithic RPC coordinate` by `#unbundle` node 1. The host-key path
//! (`host_keypair`, `host_private_key`, `ssh_agent`, `ssh_agent_add`) travels with hosts rather than
//! with auth because `AddHostKey` and `ListHostKeyCandidates` are host-service methods, and moving
//! it here cuts the `host_tooling ⇄ ssh_agent` cycle as a side effect.

// Encrypting an answer for the peer that raised the prompt (#vault-prompt 4/5).
pub mod adb_devices;
pub mod answer_encryption;
pub mod askpass;
pub mod coder_derived_hosts;
pub mod coder_lifecycle;
pub mod coder_rest;
pub mod coder_workspaces;
pub mod cross_host_approval;
pub mod deploy_targets;
pub mod derived_hosts;
pub mod github_cli;
pub mod host_desktop_targets;
pub mod host_key_pins;
pub mod host_keypair;
pub mod host_lifecycle;
pub mod host_messages;
pub mod host_private_key;
pub mod host_prompt_stream;
pub mod host_prompts;
pub mod host_registry;
pub mod host_stats;
pub mod host_tooling;
pub mod host_tooling_cache;
pub mod ios_simulators;
mod no_user_processes;
pub mod operator_prompt_store;
mod peer_prompt_follow;
pub mod remote_desktop_probe;
pub mod ssh_agent;
pub mod ssh_agent_add;
pub mod ssh_config;
pub mod x11_displays;

pub mod service;
pub mod stream;
/// Shared test helpers, ungated like `tddy_daemon::test_util` is: the integration suites in
/// `tests/` reach for them, and a `#[cfg(test)]` module is invisible from there.
pub mod test_util;

// The interface: who a request may be routed to and how, and the hosts roster's port.
pub use tddy_host_service_api::api;
pub use tddy_host_service_api::api::{host_roster_port, multi_host, peer_forwarding, peer_routing};

pub use github_cli::{GhUser, GithubCli, GithubCliRefusal};
pub use service::HostServiceImpl;
pub use service::{DerivedHostResolutionError, ResolvedDerivedHost};
pub use stream::{MpscHostPromptStream, MpscHostStatsStream};

// The handler tests that came out of `connection_service` with the code they exercise. They drive
// `HostServiceImpl` through the `host.HostService` trait, which is what the service now answers on.
#[cfg(test)]
mod derived_hosts_handler_tests;
#[cfg(all(test, unix))]
mod github_cli_unit_tests;
#[cfg(test)]
mod host_add_key_handler_tests;
#[cfg(test)]
mod host_stats_handler_unit_tests;
#[cfg(test)]
mod host_tooling_handler_unit_tests;
#[cfg(test)]
mod known_hosts_handler_unit_tests;
#[cfg(test)]
mod ssh_agent_block_handler_tests;
#[cfg(test)]
mod ssh_config_handler_tests;
#[cfg(all(test, unix))]
mod test_user_processes;
