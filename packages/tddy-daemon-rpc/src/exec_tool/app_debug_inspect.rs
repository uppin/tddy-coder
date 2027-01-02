//! The `AppDebugReadState` and `AppDebugQueryDom` tools served through the exec-tool handler
//! (`#app-debug` n4).
//!
//! Its own module, beside [`crate::exec_tool::app_debug`]'s log tools, holding only what the
//! inspect tools add: the `WindowRequest` their arguments ask for, and the tool result an inspect
//! answer carries. The gate, the pump and the auditing stay in `app_debug.rs`, shared with the
//! log tools.

use tddy_service_interface::proto::app_debug::{
    answer_request_request::Answer, window_request::Body, DomElement, QueryDom, ReadState,
};
use tddy_tool_engine_session_tools::app_debug_tools::{APP_DEBUG_QUERY_DOM, APP_DEBUG_READ_STATE};

use super::app_debug::an_optional_u64;

/// Whether `tool_name` is one of the two inspect tools (`#app-debug` n4); both name a window.
pub(super) fn is_an_inspect_tool(tool_name: &str) -> bool {
    matches!(tool_name, APP_DEBUG_READ_STATE | APP_DEBUG_QUERY_DOM)
}

/// The `WindowRequest` body an inspect tool's arguments ask for; the pump mints its `request_id`.
pub(super) fn the_inspect_request(
    tool_name: &str,
    args: &serde_json::Value,
) -> Result<Body, String> {
    match tool_name {
        APP_DEBUG_READ_STATE => Ok(Body::ReadState(ReadState {
            name: an_optional_string(args, "name")?.unwrap_or_default(),
        })),
        APP_DEBUG_QUERY_DOM => Ok(Body::QueryDom(QueryDom {
            selector: a_required_string(args, "selector")?,
            root: an_optional_string(args, "root")?.unwrap_or_default(),
            limit: an_optional_u64(args, "limit")?.unwrap_or(0) as u32,
            styles: an_optional_string_list(args, "styles")?,
        })),
        other => unreachable!("only the two inspect tools are dispatched here, not {other}"),
    }
}

/// The tool result an inspect answer carries, or `None` for an answer that is not an inspect one.
pub(super) fn the_result(answer: &Answer) -> Option<String> {
    match answer {
        Answer::StateReaders(readers) => {
            Some(serde_json::json!({ "names": readers.names }).to_string())
        }
        Answer::StateValue(value) => Some(
            serde_json::json!({
                "name": value.name,
                "json": value.json,
                "truncated": value.truncated,
            })
            .to_string(),
        ),
        Answer::DomMatches(matches) => Some(
            serde_json::json!({
                "total": matches.total,
                "elements": matches.elements.iter().map(the_element).collect::<Vec<_>>(),
            })
            .to_string(),
        ),
        _ => None,
    }
}

/// One matched element as the tool result carries it; its `box` is `null` when the window gave none.
fn the_element(element: &DomElement) -> serde_json::Value {
    serde_json::json!({
        "tag": element.tag,
        "id": element.id,
        "classes": element.classes,
        "attributes": element.attributes,
        "text": element.text,
        "box": element.r#box.as_ref().map(|box_| serde_json::json!({
            "x": box_.x,
            "y": box_.y,
            "width": box_.width,
            "height": box_.height,
        })),
        "visible": element.visible,
        "styles": element.styles,
    })
}

/// A required string argument: an error naming the field when it is absent or not a string — the
/// tool schema types it as a required string, so the daemon enforces the type instead of
/// substituting a default.
fn a_required_string(args: &serde_json::Value, field: &str) -> Result<String, String> {
    match args.get(field) {
        Some(value) => value
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("{field} must be a string, not {value}")),
        None => Err(format!("tool needs {field} (a string)")),
    }
}

/// An optional string argument: `None` when the key is absent, and an error naming the field when
/// it is present but not a string — the tool schema types it as a string, so the daemon enforces
/// the type instead of coercing a wrong one to the default.
fn an_optional_string(args: &serde_json::Value, field: &str) -> Result<Option<String>, String> {
    match args.get(field) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(|s| Some(s.to_string()))
            .ok_or_else(|| format!("{field} must be a string, not {value}")),
    }
}

/// An optional list-of-strings argument: empty when the key is absent, and an error naming the
/// field when it is present but not a list of strings — the tool schema types it as an array of
/// strings, so the daemon enforces the type instead of coercing a wrong one to the default.
fn an_optional_string_list(args: &serde_json::Value, field: &str) -> Result<Vec<String>, String> {
    match args.get(field) {
        None => Ok(Vec::new()),
        Some(value) => {
            let items = value
                .as_array()
                .ok_or_else(|| format!("{field} must be a list of strings, not {value}"))?;
            items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_string)
                        .ok_or_else(|| format!("{field} must hold strings, not {item}"))
                })
                .collect()
        }
    }
}
