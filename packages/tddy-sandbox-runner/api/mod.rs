//! The vocabulary of a host that drives a jail's runner.

mod channel;
pub mod egress_policy;
mod exec_plan;
mod host_relay;
mod relay;

pub use channel::{SandboxClient, SessionChannelClient, SessionFrameStream};
pub use egress_policy::{EgressGuard, EgressRefusal};
pub use exec_plan::{ExecPlan, ExecPlanFile};
pub use host_relay::HostRelay;
pub use relay::{
    HostRelayConfig, HostRpcHandler, HostTerminalEvent, HostToolHandler, NullRpcHandler,
    NullToolHandler, IN_JAIL_TOOL_TIMEOUT,
};

/// Where conversation worktrees live under the session worktree.
///
/// The same directory `tddy_subagent_worktree::SUBAGENT_WORKTREES_DIR` names; the runner cannot
/// depend on that crate (it would put the git mechanics inside every jail), so
/// `tddy-daemon-sandbox`, which depends on both, pins the two equal in a test.
pub const CONVERSATION_WORKTREES_DIR: &str = "tmp/subagent-worktrees";
