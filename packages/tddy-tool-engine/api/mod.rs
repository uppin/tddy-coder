//! The interface of `tddy-tool-engine`: the tool outcome, the static exec catalog, the definitions an
//! agent's tool server is given, `StartSession`'s arguments, the exec-tool service's names, the follow
//! page and its cursor, the watch and inbox limits, a session's tool role, the start ledger, and the ports that run and list exec tools.

pub mod agent_tools;
pub mod catalog;
pub mod exec_tool;
pub mod exec_tools;
pub mod follow;
pub mod inbox;
pub mod offered_tools;
pub mod outcome;
pub mod session_tool_role;
pub mod session_tools;
pub mod shell_exec_tools;
pub mod start_ledger;
pub mod start_session_args;
pub mod watch;
