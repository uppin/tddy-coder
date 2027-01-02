//! The work-item file tools: what a work item carries, attached and detached on the queue
//! (`#workqueue` work item files). Owner writes and reads under `work_queue_access`; the list is
//! also offered to a session the item addresses — a child may re-read what it was given.
//!
//! An agent attaches a file the **queue-owner host** can already read: a path under a session's
//! uploads or artifacts — the owning session's own by default, another session of the queue's
//! project with `source_session_id` — or one inside the project's main repository. An upload from a
//! browser rides the staged path instead — that arm is the web's, and no agent stages bytes.

use serde_json::{json, Value};

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const WORK_ITEM_ATTACH_FILE: &str = "work_item_attach_file";
pub const WORK_ITEM_DETACH_FILE: &str = "work_item_detach_file";
pub const WORK_ITEM_LIST_FILES: &str = "work_item_list_files";

pub const WORK_ITEM_FILE_TOOL_NAMES: [&str; 3] = [
    WORK_ITEM_ATTACH_FILE,
    WORK_ITEM_DETACH_FILE,
    WORK_ITEM_LIST_FILES,
];

pub fn work_item_file_tool_defs() -> Vec<ToolDef> {
    let schema = |extra: Value, required: &[&str]| {
        let mut properties = json!({
            "item_id": { "type": "string", "description": "The work item (id as work_queue_status lists it)." },
            TARGET_DAEMON_INSTANCE_ID: {
                "type": "string",
                "description": "The host that holds the queue, as work_queue_list reports it; empty for this host."
            },
            "queue_id": {
                "type": "string",
                "description": "The work queue — the id of the session that owns it. The calling session's own queue when omitted."
            },
        });
        for (key, value) in extra.as_object().into_iter().flatten() {
            properties[key] = value.clone();
        }
        json!({ "type": "object", "properties": properties, "required": required })
    };
    vec![
        tool_def(
            WORK_ITEM_ATTACH_FILE,
            "Attach a file to a work item: every session later started for the item receives it as a start attachment. The source is a path under a session's uploads or artifacts — the queue owner's own session by default, or another session of the queue's project named with source_session_id — or a path inside the project's main repository. At most 20 files per item, each at most the daemon's maximum attachment size; a name the item already carries is refused.",
            schema(
                json!({
                    "basename": { "type": "string", "description": "The name the file carries inside the item — one path segment; a name the item already carries is refused." },
                    "upload_relative_path": { "type": "string", "description": "A file a user uploaded to the source session, as <upload_id>/<file_name> under its uploads/. Name exactly one source." },
                    "artifact_relative_path": { "type": "string", "description": "A path under the source session's artifacts (relative to artifacts/). Name exactly one source." },
                    "repo_file_path": { "type": "string", "description": "A path inside the project's main repository. Name exactly one source." },
                    "source_session_id": { "type": "string", "description": "The session the file is read from: the queue owner's own session when omitted, or another session of the queue's project. A repo_file_path belongs to no session, so it refuses one." },
                }),
                &["item_id", "basename"],
            ),
        ),
        tool_def(
            WORK_ITEM_DETACH_FILE,
            "Remove one of a work item's files by basename. A session already started for the item keeps its own materialized copy.",
            schema(json!({}), &["item_id", "basename"]),
        ),
        tool_def(
            WORK_ITEM_LIST_FILES,
            "List the files a work item carries, with their sizes.",
            schema(json!({}), &["item_id"]),
        ),
    ]
}
