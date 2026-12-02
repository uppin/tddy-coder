//! The automation tools offer event triggers and the stop/resume actions (`#automations` 3/4).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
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
