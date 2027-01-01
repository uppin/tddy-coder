//! The daemon's sandbox orchestration: starting a jailed session, provisioning the workspace tool
//! sandbox, and the plans that describe both.
//!
//! Extracted from `tddy-daemon` by `#unbundle` node 3. It has the **best test locality in that
//! crate** — 62 lines of inline `#[cfg(test)]` against 5,494 lines of dedicated integration suites
//! — which is the strongest possible position from which to move code, because the tests that prove
//! the behaviour move with it unrewritten.
//!
//! # Why this is a crate and `tddy-spawn` is another
//!
//! Discovery refuted the assumption that sandbox and spawn are one cluster. They share **no**
//! `crate::` edge — the sandbox modules never touch `spawner` — and their dependency sets are
//! disjoint: the `tddy-sandbox*` crates here against `tddy-supervisor` there. Confinement and
//! privileged fork are different concerns, and one crate would have forced every sandbox consumer to
//! link the supervisor.
//!
//! # What this move proves
//!
//! `tddy-sandbox-app` consumed `tddy_daemon::{sandbox_session, tool_engine}` before this node. It
//! now depends on **this** crate and not on `tddy-daemon` at all — a dependency **reversal**, and
//! the node's most checkable outcome. It is asserted in
//! `tests/sandbox_app_dependency_reverses.rs`, not merely described.
//!
//! The two symbols this subsystem reached the 23,099-line god module for —
//! the activity feed and `now_unix_ms` — are node 1's, and they are the whole reason this can leave:
//! it publishes into the feed through [`tddy_daemon_kernel_api::api::agent_activity::AgentActivitySink`].
//!
//! # The one edge that could not simply move
//!
//! [`sandbox_session::SandboxSessionState`] carried a
//! `tddy_daemon::session_toolcall::ManagedWorkflow`, which stays in `tddy-daemon` for node 8 — so
//! importing it here would be a cycle. It was never *called*: the field is a drop-carrier, held only
//! so the workflow's socket is cleaned up when the session ends. It is therefore held as
//! [`sandbox_session::SessionScopedResource`], a `Send + Sync` marker the daemon hands its concrete
//! value to. `Box<dyn Trait>` drops through the vtable, so the destructor that runs is still
//! `ManagedWorkflow`'s.

pub use tddy_daemon_sandbox_api::api;

pub mod action_service;
pub mod build_action_sandbox;
mod conversation_tool;
mod exec_tools_slot;
pub use exec_tools_slot::{exec_tools, install_exec_tools, ExecToolsAlreadyInstalled, NoExecTools};
mod host_binary_libraries;
mod host_relay_slot;
pub use host_relay_slot::{host_relay, install_host_relay, HostRelayAlreadyInstalled, NoHostRelay};
pub mod jail_exit_watch;
mod jail_host_bridge;
#[cfg(all(test, unix))]
mod jail_test_support;
mod main_recording;
mod runner_paths;
mod runner_spawn;
pub mod sandbox_action;
mod sandbox_backend_slot;
pub use sandbox_backend_slot::{install_sandbox_backend, sandbox_backend};
pub mod sandbox_plan_builder;
pub mod sandbox_runtime;
pub mod sandbox_session;
mod stdio_framing;
pub use stdio_framing::{
    install_stdio_framing, stdio_framing, NoStdioFraming, StdioFramingAlreadyInstalled,
};
#[cfg(all(test, unix))]
mod sandbox_session_liveness_tests;
#[cfg(all(test, unix))]
mod sandbox_session_stop_all_tests;
pub mod tab_jail_paths;
pub mod tab_jails;
pub mod task_service;
mod task_view;
pub mod tool_jail;
pub mod workspace_jails;
pub mod workspace_tool_sandbox;

#[cfg(test)]
mod tests {
    /// The jail finds a conversation's worktree where the host created it; the runner cannot depend
    /// on the crate that names the directory, so this pins the two spellings together.
    #[test]
    fn the_jail_and_the_host_agree_where_conversation_worktrees_live() {
        assert_eq!(
            tddy_sandbox_runner_api::api::CONVERSATION_WORKTREES_DIR,
            tddy_subagent_worktree_api::api::layout::SUBAGENT_WORKTREES_DIR
        );
    }
}
