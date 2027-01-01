use crate::changeset::model::{Changeset, SessionEntry, StateTransition};
use tddy_workflow::ids::WorkflowState;

/// Append a session and update state.
pub fn append_session_and_update_state(
    changeset: &mut Changeset,
    session_id: String,
    tag: &str,
    new_state: WorkflowState,
    agent: &str,
    system_prompt_file: Option<String>,
) {
    let now = chrono::Utc::now().to_rfc3339();
    changeset.sessions.push(SessionEntry {
        id: session_id.clone(),
        agent: agent.to_string(),
        tag: tag.to_string(),
        created_at: now.clone(),
        system_prompt_file,
    });
    changeset.state.session_id = Some(session_id);
    changeset.state.history.push(StateTransition {
        state: new_state.clone(),
        at: now.clone(),
    });
    changeset.state.current = new_state;
    changeset.state.updated_at = now;
}
