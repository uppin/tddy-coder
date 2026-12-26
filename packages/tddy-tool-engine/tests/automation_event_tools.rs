//! The automation tools offer event triggers and the stop/resume actions (`#automations` 3/4).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md

#![allow(unexpected_cfgs)]

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
#[cfg(not(tddy_bazel_api))]
use tddy_automations::api::limits;
#[cfg(tddy_bazel_api)]
use tddy_automations_api::api::limits;
use tddy_tool_engine::automation_tools::{
    automation_tool_defs, CREATE_AUTOMATION, UPDATE_AUTOMATION,
};

fn property_of(tool: &str, property: &str) -> Value {
    let def = automation_tool_defs()
        .into_iter()
        .find(|def| def.name == tool)
        .unwrap_or_else(|| panic!("{tool} is defined"));
    let schema: Value = serde_json::from_str(&def.input_schema_json).expect("the schema is JSON");
    schema["properties"][property].clone()
}

#[test]
fn create_and_update_offer_event_triggers() {
    for tool in [CREATE_AUTOMATION, UPDATE_AUTOMATION] {
        // When
        let trigger = property_of(tool, "trigger");

        // Then
        assert_eq!(
            trigger["properties"]["kind"]["enum"],
            json!(["cron", "interval", "event"]),
            "{tool}"
        );
        for field in ["kinds", "session_ids", "delay_secs", "cancel_on"] {
            assert!(
                trigger["properties"].get(field).is_some(),
                "{tool}'s trigger offers {field}: {trigger}"
            );
        }
        assert_eq!(
            trigger["properties"]["delay_secs"]["maximum"],
            json!(86_400),
            "{tool}"
        );
    }
}

#[test]
fn create_and_update_offer_the_stop_and_resume_actions() {
    for tool in [CREATE_AUTOMATION, UPDATE_AUTOMATION] {
        // When
        let action = property_of(tool, "action");

        // Then
        assert_eq!(
            action["properties"]["kind"]["enum"],
            json!([
                "send_turn",
                "post_message",
                "stop_session",
                "resume_session"
            ]),
            "{tool}"
        );
        assert_eq!(
            action["required"],
            json!(["kind", "session_id"]),
            "{tool}: text is required only by the delivery actions"
        );
    }
}

#[test]
fn the_event_trigger_kinds_are_the_watch_kinds_less_the_excluded_ones() {
    // Given the kinds a session watch takes
    let mut watchable: Vec<&str> = tddy_tool_engine::project_home_watch_tools::WATCH_KINDS.to_vec();

    // When the event trigger's own lists are put together
    let mut event_kinds: Vec<&str> = limits::EVENT_KINDS
        .iter()
        .chain(&limits::EXCLUDED_EVENT_KINDS)
        .copied()
        .collect();

    // Then they name the same kinds
    watchable.sort_unstable();
    event_kinds.sort_unstable();
    assert_eq!(event_kinds, watchable);
}
