//! `work_item_attach_file` names a session's uploads (and another session's files) as a source.
//! Changeset: `docs/dev/1-WIP/2026-11-30-work-item-attach-session-files.md`.

use pretty_assertions::assert_eq;
use serde_json::Value;
use tddy_tool_engine_session_tools::work_item_file_tools::{
    work_item_file_tool_defs, WORK_ITEM_ATTACH_FILE,
};

fn attach_schema() -> Value {
    let def = work_item_file_tool_defs()
        .into_iter()
        .find(|def| def.name == WORK_ITEM_ATTACH_FILE)
        .expect("work_item_attach_file is defined");
    serde_json::from_str(&def.input_schema_json).expect("a JSON schema")
}

#[test]
fn the_attach_tool_offers_an_upload_source_and_a_source_session() {
    let schema = attach_schema();
    let mut sources: Vec<&str> = [
        "artifact_relative_path",
        "repo_file_path",
        "upload_relative_path",
        "source_session_id",
    ]
    .into_iter()
    .filter(|key| schema["properties"].get(*key).is_some())
    .collect();
    sources.sort();
    assert_eq!(
        sources,
        vec![
            "artifact_relative_path",
            "repo_file_path",
            "source_session_id",
            "upload_relative_path",
        ]
    );
}

#[test]
fn the_attach_tool_describes_the_upload_address_shape() {
    let description = attach_schema()["properties"]["upload_relative_path"]["description"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(
        description.contains("<upload_id>/<file_name>"),
        "the description names the upload address shape: {description:?}"
    );
}
