//! Starting a `CodingAgentSession` over a real driver, for the suites in this crate: the
//! wiring the daemon's roster does in production (#flat-t4 18), shared here.

use std::sync::Arc;

use tddy_agent_backend::adapters::PreparedAcpHooks;
use tddy_agent_backend::{
    AcpAgentCommand, AcpDriver, HeadlessCommand, HeadlessDriver, OpenSession,
};
use tddy_coding_subagent::{CodingAgentSession, ParkedPermissions};
use tddy_discovery::subagent::SubagentError;

/// Spawn the agent from `command`, open (or resume) its ACP session, and hold both — and
/// `hooks`, the ones its launch prepared: the driver runs with `hooks.hooks`, the open is
/// bracketed by `hooks.opens`, and both are held for exactly the session's lifetime.
pub async fn start(
    fs: Arc<dyn tddy_fs_contract::Fs>,
    command: AcpAgentCommand,
    open: OpenSession,
    model: String,
    hooks: PreparedAcpHooks,
) -> Result<CodingAgentSession, SubagentError> {
    let permissions = Arc::new(ParkedPermissions::default());
    let driver = AcpDriver::spawn(fs, command, permissions.clone(), hooks.hooks.clone())
        .map_err(|e| SubagentError::from(format!("could not start the coding agent: {e}")))?;
    let conversation = tddy_agent_backend::open_acp_conversation(driver, open, &hooks)
        .await
        .map_err(|e| SubagentError::from(format!("could not open the coding agent: {e}")))?;
    Ok(CodingAgentSession::with_conversation(
        Arc::new(conversation),
        permissions,
        model,
        Some(hooks),
    ))
}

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
