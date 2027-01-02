//! The route an orchestrator reaches a session of a shipped agent by (`#orchestra` 7/9): decided
//! from the agent's embedded spec and where the session runs.

use pretty_assertions::assert_eq;
use tddy_coding_agent_specs::embedded_spec;
use tddy_tool_engine_contract::DeliveryRoute;
use tddy_tool_engine_session_tools::delivery_route::{delivery_route_for, DeliveryInputs};

const PEER_NAME: &str = "the-childs-peer-name";

fn route_of(agent: &str, on_target: bool, orchestrator_is_native_peer: bool) -> DeliveryRoute {
    let spec = embedded_spec(agent).expect("built in");
    delivery_route_for(&DeliveryInputs {
        peer_name: PEER_NAME,
        agent_has_peer_name: spec.peer_name().is_some(),
        on_target,
        orchestrator_is_native_peer,
    })
}

#[test]
fn a_local_claude_child_of_a_claude_orchestrator_is_reached_natively_by_its_peer_name() {
    assert_eq!(
        route_of("claude", false, true),
        DeliveryRoute::Native {
            peer_name: PEER_NAME.to_string()
        }
    );
}

#[test]
fn a_child_on_a_target_is_reached_through_its_terminal_even_when_native_is_possible() {
    assert_eq!(route_of("claude", true, true), DeliveryRoute::Terminal);
}

#[test]
fn a_local_cursor_child_is_reached_through_its_inbox() {
    assert_eq!(route_of("cursor", false, true), DeliveryRoute::Inbox);
}

#[test]
fn a_claude_child_of_an_orchestrator_without_native_messaging_is_reached_through_its_inbox() {
    assert_eq!(route_of("claude", false, false), DeliveryRoute::Inbox);
}
