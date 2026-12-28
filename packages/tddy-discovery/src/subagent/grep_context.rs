//! The Local path's context windows for a `GREP` — the files-read half of the context vocabulary.
//!
//! The values (`ContextLine`, `GrepContext`, [`GREP_CONTEXT_LINE_CEILING`]) and the window
//! computation over lines in hand live in the crate's interface
//! ([`crate::api::subagent::grep_context`]), re-exported here; reading the searched file through
//! the disk port to attach its windows is this module's.

use crate::api::subagent::grep_context::{context_window, GrepContext};

/// Attach each match's `context` window, computed from the searched file's own lines — the Local
/// path's answer to what the engine folds out of ripgrep's `context` events, in the same
/// `{lineNumber, text, relation}` shape, so a caller cannot tell which path answered. A window
/// clamps at the file's edges: fewer lines than asked for, never padding and never an error. A
/// [`GrepContext`] of zero on both sides attaches nothing, so the entries keep their context-free
/// shape byte for byte.
pub(super) fn with_local_windows(
    fs: &dyn tddy_fs_contract::Fs,
    mut matches: Vec<serde_json::Value>,
    context: GrepContext,
) -> Vec<serde_json::Value> {
    if context.before == 0 && context.after == 0 {
        return matches;
    }
    // One read per file, however many matches it gave: a scan's matches cluster on few files.
    let mut files: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for entry in matches.iter_mut() {
        let (Some(path), Some(line_number)) = (
            entry["data"]["path"]["text"].as_str().map(str::to_owned),
            entry["data"]["line_number"].as_u64(),
        ) else {
            continue;
        };
        let lines = files.entry(path).or_insert_with_key(|path| {
            fs.read_to_string(std::path::Path::new(path))
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect()
        });
        let window = context_window(lines, line_number, context);
        if !window.is_empty() {
            // Serializing a struct with string fields cannot fail, and an empty window is
            // skipped above — the key is only ever present when context was asked for and found.
            entry["context"] = serde_json::to_value(window).expect("ContextLine serializes");
        }
    }
    matches
}
