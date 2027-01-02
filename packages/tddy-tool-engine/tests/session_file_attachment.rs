//! A session file's `attachment` entry is an attachment `StartSession` accepts: the session-file
//! tools are a library part, which may not name the engine's interface that parses it.

use tddy_tool_engine_api::api::start_session_args::HostDocumentAttachment;
use tddy_tool_engine_session_tools::session_file_tools::attachment_for;
use tddy_worktree_service_rules::session_target::HomeCaller;

#[test]
fn the_attachment_parses_as_a_start_session_attachment() {
    let orchestrator = HomeCaller {
        session_id: "01a1fdd8-dea7-7e70-9945-d66127579ec2".to_string(),
        project_id: "019d105b-ac0f-78d3-9a89-409731145a3a".to_string(),
    };

    let attachment = attachment_for(&orchestrator, "host-a", "brief.md");

    let parsed: Result<HostDocumentAttachment, _> = serde_json::from_value(attachment);
    assert!(parsed.is_ok(), "{parsed:?}");
}
