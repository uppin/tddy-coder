//! How `subagent_status` reports the roster: each agent's state as words, and when a wait for
//! readiness is over.

/// A roster status as the word the tool reports, and the `data-` value a UI would key on.
///
/// UNSPECIFIED is reported as `"unknown"` rather than `"idle"`, and the distinction is the whole
/// reason this tool exists: an agent nothing has been observed of is not an agent that is free, and
/// telling the main agent it is idle would have it dispatch work to a row the daemon cannot
/// currently account for.
fn agent_status_word(status: i32) -> &'static str {
    use tddy_service_interface::proto::types::SessionAgentStatus;
    match SessionAgentStatus::try_from(status) {
        Ok(SessionAgentStatus::Idle) => "idle",
        Ok(SessionAgentStatus::Running) => "running",
        Ok(SessionAgentStatus::ExecutingTool) => "executing_tool",
        Ok(SessionAgentStatus::WaitingForInput) => "waiting_for_input",
        Ok(SessionAgentStatus::Connecting) => "connecting",
        Ok(SessionAgentStatus::Error) => "error",
        Ok(SessionAgentStatus::Unspecified) | Err(_) => "unknown",
    }
}

/// The clone state as a word. `local` is a state of its own, not a synonym for `ready`: there is no
/// checkout behind a local agent, so saying "ready" would imply one exists.
fn clone_state_word(state: i32) -> &'static str {
    use tddy_service_interface::proto::session_agents_svc::AgentCloneState;
    match AgentCloneState::try_from(state) {
        Ok(AgentCloneState::Local) => "local",
        Ok(AgentCloneState::Provisioning) => "provisioning",
        Ok(AgentCloneState::Ready) => "ready",
        Ok(AgentCloneState::Error) => "error",
        Ok(AgentCloneState::Unspecified) | Err(_) => "unknown",
    }
}

/// One roster row as the JSON `subagent_status` reports.
fn agent_status_json(agent: &crate::session_agents::AgentStatus) -> serde_json::Value {
    let entry = &agent.entry;
    let mut row = serde_json::json!({
        "agentId": entry.agent_id,
        "label": entry.label,
        "model": entry.model,
        "daemonInstanceId": entry.daemon_instance_id,
        "status": agent_status_word(entry.status),
        "cloneState": clone_state_word(entry.clone_state),
        "replaces": entry.replaces,
        "conversations": agent
            .conversations
            .iter()
            .map(|c| match &c.cancelled_reason {
                None => serde_json::json!({ "id": c.conversation_id, "state": "open" }),
                Some(reason) => serde_json::json!({
                    "id": c.conversation_id,
                    "state": "cancelled",
                    "reason": reason,
                }),
            })
            .collect::<Vec<_>>(),
    });
    // Absent rather than empty when nothing has been observed: `"lastActivity": {}` reads as an
    // agent that did something unnameable, which is a different claim from "nothing yet".
    if let Some(activity) = &entry.last_activity {
        row["lastActivity"] = serde_json::json!({
            "atUnixMs": activity.at_unix_ms,
            "summary": activity.summary,
        });
    }
    // Only when there is one — an empty string on every healthy row is noise the main agent has to
    // read past on every call.
    if !entry.clone_error.is_empty() {
        row["cloneError"] = entry.clone_error.clone().into();
    }
    row
}

/// The only condition `waitFor` accepts. An open-ended string would let the main agent ask to wait
/// for something nothing produces, and spend its whole deadline learning nothing.
pub(super) const WAIT_FOR_READY: &str = "ready";

/// How long `subagent_status { waitFor }` parks when the caller names no deadline.
pub(super) const SUBAGENT_STATUS_DEFAULT_WAIT_MS: u64 = 30_000;

/// The longest it parks whatever the caller names. One tool call holding the main agent for ten
/// minutes is worse than one returning "still connecting" and letting it decide.
pub(super) const SUBAGENT_STATUS_MAX_WAIT_MS: u64 = 120_000;

/// Whether waiting on this status could still change anything.
///
/// Promptable is `status ∉ { CONNECTING, ERROR }` — the two states in which a prompt is refused —
/// but only one of them is worth waiting through, so this is the wait's condition rather than
/// promptability itself.
pub(super) fn readiness_is_settled(status: i32) -> bool {
    use tddy_service_interface::proto::types::SessionAgentStatus as Status;
    match Status::try_from(status) {
        // The one state a later frame is expected to move out of: the checkout behind the agent is
        // still being built, which is precisely what the caller asked to be told about.
        Ok(Status::Connecting) => false,
        // A failed checkout is not something waiting will fix. The wait ends and reports the state,
        // so the main agent can say why it gave up — rather than spending the whole deadline to
        // report the same failure later, and as a timeout.
        Ok(Status::Error) => true,
        // Promptable. UNSPECIFIED counts, the unnamed discriminant of a newer daemon included: it is
        // what a roster restored from `.session.yaml` honestly reports for an agent whose checkout
        // is on disk and perfectly promptable, so treating it as not-ready would park every wait on
        // a restarted daemon until its deadline.
        _ => true,
    }
}

/// The tool result for `report`, with `timedOut` only when a wait was actually asked for.
///
/// A field that is always `false` on a call that could not time out reads as a guarantee about a
/// wait that never happened, so a plain read carries no `timedOut` at all.
pub(super) fn status_report_json(
    report: &crate::session_agents::RosterStatusReport,
    timed_out: Option<bool>,
) -> String {
    let mut payload = serde_json::json!({
        "sessionId": report.session_id,
        "agents": report.agents.iter().map(agent_status_json).collect::<Vec<_>>(),
    });
    // `null` rather than omitted: "no frame has ever arrived" is a state the caller should be able
    // to read off the field, not infer from its absence.
    payload["appliedRev"] = match report.applied_rev {
        Some(rev) => rev.into(),
        None => serde_json::Value::Null,
    };
    if let Some(refusal) = &report.refusal {
        payload["refusal"] = refusal.clone().into();
    }
    if let Some(timed_out) = timed_out {
        payload["timedOut"] = timed_out.into();
    }
    payload.to_string()
}
