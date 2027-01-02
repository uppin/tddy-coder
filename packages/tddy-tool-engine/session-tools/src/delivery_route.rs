//! How an orchestrator best reaches one of its sessions (`#orchestra` 7/9), as `ListProjectSessions`
//! reports it per session:
//!
//! - **native** — the session's agent has native peer messaging (`coding_agent.peer_name`) and runs
//!   on this host, as the orchestrator does: message it by its peer name, agent to agent;
//! - **terminal** — the session runs on a target (Coder, SSH): type into its TUI with
//!   `SendSessionMessage`, which reaches the remote agent where no `tddy-tools` runs;
//! - **inbox** — any other session: `PostSessionMessage`, read from its inbox, which wakes it.
//!
//! The route is a function of the agent's spec and where the session runs, never of the agent's
//! name.

use tddy_tool_engine_contract::DeliveryRoute;

/// What a session's route is decided from.
#[derive(Debug, Clone)]
pub struct DeliveryInputs<'a> {
    /// The session's native peer name, as it was launched under (`#orchestra` 2/9's
    /// `native_peer_name_of`); the daemon computes it, this module only routes by it.
    pub peer_name: &'a str,
    /// Whether the session's agent has native peer messaging; `false` for a session with no coding
    /// agent (a workspace).
    pub agent_has_peer_name: bool,
    /// Whether its agent runs on a target rather than on this host.
    pub on_target: bool,
    /// Whether the orchestrator asking has native peer messaging itself.
    pub orchestrator_is_native_peer: bool,
}

/// The route an orchestrator best reaches the session described by `inputs` by.
pub fn delivery_route_for(inputs: &DeliveryInputs<'_>) -> DeliveryRoute {
    if inputs.on_target {
        return DeliveryRoute::Terminal;
    }
    if inputs.agent_has_peer_name && inputs.orchestrator_is_native_peer {
        return DeliveryRoute::Native {
            peer_name: inputs.peer_name.to_string(),
        };
    }
    DeliveryRoute::Inbox
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER_NAME: &str = "the-childs-peer-name";

    #[test]
    fn a_session_without_an_agent_is_reached_through_its_inbox() {
        assert_eq!(
            delivery_route_for(&DeliveryInputs {
                peer_name: PEER_NAME,
                agent_has_peer_name: false,
                on_target: false,
                orchestrator_is_native_peer: true,
            }),
            DeliveryRoute::Inbox
        );
    }
}
