//! Starting a `CodingAgentSession` over a headless driver, for the headless suites of this crate:
//! the wiring the daemon's roster does in production (#flat-t4 18). Apart from `support`, so a
//! suite compiles only the helper it calls.

use std::sync::Arc;

use tddy_agent_backend::{HeadlessCommand, HeadlessDriver};
use tddy_coding_subagent::CodingAgentSession;
use tddy_discovery::subagent::SubagentError;

/// A headless conversation: `command` runs the harness's CLI once per turn, and every turn after
/// the first resumes the session the CLI named on the first. Nothing runs until a turn is taken.
pub async fn start_headless(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    command: HeadlessCommand,
    model: String,
) -> Result<CodingAgentSession, SubagentError> {
    let conversation: Arc<dyn tddy_agent_backend::ConversationDriver> =
        Arc::new(HeadlessDriver::new(fs, command));
    Ok(CodingAgentSession::over(conversation, model))
}
