//! The per-call rule, in one place: which root a conversation's tool call runs at, and what
//! follows a mutating one.

use std::path::PathBuf;

use tddy_subagent_worktree_api::api::conversation_id::ConversationId;
use tddy_subagent_worktree_api::api::tool_effect::ToolEffect;
use tddy_subagent_worktree_api::api::worktree_error::WorktreeError;

use crate::change_facts::WorktreeChange;
use crate::worktree::{ConversationWorktree, ConversationWorktrees};

pub use tddy_subagent_worktree_api::api::change_facts::WORKTREE_CHANGE_KEY;

/// What recording one call's changes came to.
#[derive(Debug)]
pub(crate) struct ConversationRun {
    /// Present for every [`ToolEffect::Mutating`] call whose commit succeeded; `None` for a read.
    pub(crate) change: Option<WorktreeChange>,
    /// Why recording a mutating call that already ran failed. The tool's output is still the
    /// truth about what it did — its effects are on disk, uncommitted — so it is reported beside
    /// it, not instead of it.
    pub(crate) commit_error: Option<String>,
}

impl ConversationRun {
    /// `result_json` as the caller should see it: with the call's [`WorktreeChange`] merged in, or
    /// with `"worktreeChange": {"error": …}` when the commit failed, or untouched for a read.
    pub fn merge(&self, result_json: &str) -> String {
        match (&self.change, &self.commit_error) {
            (Some(change), _) => with_worktree_change(result_json, change),
            (None, Some(error)) => with_worktree_value(
                result_json,
                serde_json::json!({ "error": format!("the call ran, but its worktree commit failed: {error}") }),
            ),
            (None, None) => result_json.to_string(),
        }
    }
}

/// The root `tool_name`'s call runs at, and — for a mutating call, whose worktree is created if
/// needed — the worktree to commit it in.
pub(crate) async fn call_root(
    worktrees: &ConversationWorktrees,
    conversation: &ConversationId,
    tool_name: &str,
) -> Result<(PathBuf, Option<ConversationWorktree>), WorktreeError> {
    Ok(match ToolEffect::of(tool_name) {
        ToolEffect::ReadOnly => {
            let root = match worktrees.existing(conversation).await? {
                Some(worktree) => worktree.root().to_path_buf(),
                None => worktrees.session_worktree().to_path_buf(),
            };
            (root, None)
        }
        ToolEffect::Mutating => {
            let worktree = worktrees.ensure(conversation).await?;
            (worktree.root().to_path_buf(), Some(worktree))
        }
    })
}

/// `result_json` with `"worktreeChange": change` added to its top-level object. A result that is
/// not a JSON object is wrapped as `{"result": <it>, "worktreeChange": …}` so the change is never
/// dropped.
pub fn with_worktree_change(result_json: &str, change: &WorktreeChange) -> String {
    let change = serde_json::to_value(change).expect("a WorktreeChange serializes to JSON");
    with_worktree_value(result_json, change)
}

fn with_worktree_value(result_json: &str, change: serde_json::Value) -> String {
    let mut object = match serde_json::from_str::<serde_json::Value>(result_json) {
        Ok(serde_json::Value::Object(object)) => object,
        Ok(other) => serde_json::Map::from_iter([("result".to_string(), other)]),
        // Text that is not JSON is still a result; keep it as a string.
        Err(_) => serde_json::Map::from_iter([(
            "result".to_string(),
            serde_json::Value::String(result_json.to_string()),
        )]),
    };
    object.insert(WORKTREE_CHANGE_KEY.to_string(), change);
    serde_json::Value::Object(object).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_facts::{FileCounts, LineCounts};

    fn a_change() -> WorktreeChange {
        WorktreeChange {
            commit: Some("3f9c2ab".into()),
            files: FileCounts {
                created: 1,
                updated: 0,
                removed: 0,
            },
            lines: LineCounts {
                added: 3,
                removed: 0,
            },
        }
    }

    #[test]
    fn the_change_is_added_beside_the_tools_own_fields() {
        let merged = with_worktree_change(r#"{"bytes_written":12}"#, &a_change());
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&merged).unwrap(),
            serde_json::json!({
                "bytes_written": 12,
                "worktreeChange": {
                    "commit": "3f9c2ab",
                    "files": { "created": 1, "updated": 0, "removed": 0 },
                    "lines": { "added": 3, "removed": 0 }
                }
            })
        );
    }

    #[test]
    fn a_result_that_is_not_an_object_is_wrapped_so_the_change_is_kept() {
        let merged = with_worktree_change(r#""plain text""#, &a_change());
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&merged).unwrap()["result"],
            serde_json::json!("plain text")
        );
    }
}
