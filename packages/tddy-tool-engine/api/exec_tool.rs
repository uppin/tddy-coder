//! The names of the exec-tool service.

/// The coordinate `exec_tools.proto`'s four methods are served at.
pub const EXEC_TOOL_SERVICE: &str = "exec_tools.ExecToolService";

/// The exec-tool RPCs an in-jail `tddy-tools` may relay to its host besides `ExecuteTool` (which
/// rides the runner's own poll-gated tool slot). Read by `tddy-sandbox-runner`'s relay and by the
/// daemon's host bridge, so the two cannot disagree about the name.
///
/// `ListExecTools` is relayed so the agent's `tddy-tools` can ask, per `tools/list`, which exec tools its
/// session is offered; the runner names the jail's own session in the question.
pub const IN_JAIL_RELAYABLE_EXEC_TOOLS: [(&str, &str); 2] = [
    (EXEC_TOOL_SERVICE, "ConversationWorktree"),
    (EXEC_TOOL_SERVICE, "ListExecTools"),
];
