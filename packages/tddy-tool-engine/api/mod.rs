//! The interface of `tddy-tool-engine`: the tool outcome, the static exec catalog, the definitions an
//! agent's tool server is given, `StartSession`'s arguments, the exec-tool service's names, the follow
//! page and its cursor, the watch and inbox limits, and the port that runs one exec tool.

pub mod agent_tools;
pub mod catalog;
pub mod exec_tool;
pub mod exec_tools;
pub mod follow;
pub mod inbox;
pub mod outcome;
pub mod start_session_args;
pub mod watch;
