//! The `activity` watch kind: a session's activity items — one event per tool call, published
//! when the call ends (`completed` / `error`) — as watch events, narrowed by an optional
//! [`ActivityFilter`].
//!
//! The notice a record becomes ([`ActivityItemNotice`], [`ActivityStatus`],
//! [`ACTIVITY_TEXT_MAX_BYTES`](tddy_changeset_format::agent_activity::ACTIVITY_TEXT_MAX_BYTES)) is
//! `tddy_changeset_format::agent_activity`'s: the session-notification kernel carries the notice,
//! and the kernel sits below this crate.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

use std::sync::OnceLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use tddy_changeset_format::agent_activity::{ActivityItemNotice, ActivityStatus};

/// Which activity items a watch, or one wait on it, matches. Every field narrows; an empty filter
/// matches everything.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivityFilter {
    /// Tool names, matched exactly; empty for any tool.
    #[serde(default)]
    pub tool_names: Vec<String>,
    /// Statuses; empty for any.
    #[serde(default)]
    pub statuses: Vec<ActivityStatus>,
    /// A regular expression matched, per line, against the input and the output (`^REPORT:`).
    #[serde(default)]
    pub text: Option<String>,
    /// Path prefixes, at least one of which a changed path must start with; empty for any.
    #[serde(default)]
    pub paths: Vec<String>,
    /// The compiled `text`, compiled once per filter. Not carried on the wire and not compared:
    /// it is [`Self::text`]'s compilation, and a filter built by hand carries an empty one until
    /// its first match compiles it.
    #[serde(skip)]
    pub compiled: OnceLock<Result<Regex, String>>,
}

// Equality is the filter's fields: the compiled regex is derived from `text`, so two filters with
// the same fields are the same filter whatever their caches hold.
impl PartialEq for ActivityFilter {
    fn eq(&self, other: &Self) -> bool {
        self.tool_names == other.tool_names
            && self.statuses == other.statuses
            && self.text == other.text
            && self.paths == other.paths
    }
}

impl Eq for ActivityFilter {}

/// Why an [`ActivityFilter`] was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityFilterRefusal {
    /// `text` is not a valid regular expression; the message names where.
    InvalidText(String),
    /// A status no call has.
    UnknownStatus(String),
}

impl std::fmt::Display for ActivityFilterRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidText(why) => write!(f, "text is not a valid regular expression: {why}"),
            Self::UnknownStatus(what) => write!(
                f,
                "{what} is not a status a call ends with: statuses are completed, error"
            ),
        }
    }
}

impl ActivityFilter {
    /// The filter checked: its `text` compiles. A refused filter creates no watch.
    pub fn validated(self) -> Result<Self, ActivityFilterRefusal> {
        if let Some(text) = &self.text {
            Regex::new(text).map_err(|e| ActivityFilterRefusal::InvalidText(e.to_string()))?;
        }
        Ok(self)
    }

    /// The filter read from one watch tool's JSON `activity` argument: its statuses named as the
    /// tools take them, its `text` validated. A refused filter creates no watch and holds no wait.
    pub fn from_json(value: &Value) -> Result<Self, ActivityFilterRefusal> {
        let object = match value {
            Value::Object(object) => object,
            other => {
                return Err(ActivityFilterRefusal::InvalidText(format!(
                    "activity must be an object of filters, not {other}"
                )))
            }
        };
        let tool_names = json_strings(object.get("tool_names"), "tool_names")
            .map_err(ActivityFilterRefusal::InvalidText)?;
        let statuses = match object.get("statuses") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(statuses)) => statuses
                .iter()
                .map(|status| {
                    status
                        .as_str()
                        .and_then(ActivityStatus::parse)
                        .ok_or_else(|| {
                            ActivityFilterRefusal::UnknownStatus(format!(
                                "{status} is not a status a call ends with: statuses are completed, error"
                            ))
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(other) => {
                return Err(ActivityFilterRefusal::InvalidText(format!(
                    "statuses must name statuses, not {other}"
                )))
            }
        };
        let text = match object.get("text") {
            None | Some(Value::Null) => None,
            Some(Value::String(text)) => Some(text.clone()),
            Some(other) => {
                return Err(ActivityFilterRefusal::InvalidText(format!(
                    "text must be a regular expression, not {other}"
                )))
            }
        };
        let paths = json_strings(object.get("paths"), "paths")
            .map_err(ActivityFilterRefusal::InvalidText)?;
        Self {
            tool_names,
            statuses,
            text,
            paths,
            compiled: OnceLock::new(),
        }
        .validated()
    }

    /// Whether `item` passes every field of this filter.
    pub fn matches(&self, item: &ActivityItemNotice) -> bool {
        if !self.tool_names.is_empty() && !self.tool_names.contains(&item.tool_name) {
            return false;
        }
        if !self.statuses.is_empty() && !self.statuses.contains(&item.status) {
            return false;
        }
        if !self.paths.is_empty()
            && !item
                .changed_paths
                .iter()
                .any(|path| self.paths.iter().any(|prefix| path.starts_with(prefix)))
        {
            return false;
        }
        if let Some(text) = &self.text {
            let compiled = self
                .compiled
                .get_or_init(|| Regex::new(text).map_err(|e| e.to_string()));
            let Ok(regex) = compiled else {
                // An unvalidated filter's text is refused at creation and at the wait that names
                // it. It matches nothing rather than everything.
                return false;
            };
            return [item.input.as_str(), item.output.as_str()]
                .iter()
                .any(|side| side.lines().any(|line| regex.is_match(line)));
        }
        true
    }
}

/// The strings of a JSON array field, or why it is not one.
fn json_strings(value: Option<&Value>, field: &str) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{field} must name strings, not {item}"))
            })
            .collect(),
        Some(other) => Err(format!("{field} must name strings, not {other}")),
    }
}

#[cfg(test)]
mod cut_tests {
    use tddy_changeset_format::agent_activity::{cut_on_a_char_boundary, ACTIVITY_TEXT_MAX_BYTES};

    #[test]
    fn a_short_text_is_not_cut() {
        let (cut, truncated) = cut_on_a_char_boundary("short", ACTIVITY_TEXT_MAX_BYTES);
        assert_eq!(cut, "short");
        assert!(!truncated);
    }

    #[test]
    fn a_cut_lands_on_a_character_boundary() {
        let text = "é".repeat(ACTIVITY_TEXT_MAX_BYTES);
        let (cut, truncated) = cut_on_a_char_boundary(&text, ACTIVITY_TEXT_MAX_BYTES);
        assert!(cut.len() <= ACTIVITY_TEXT_MAX_BYTES);
        assert!(cut.chars().all(|c| c == 'é'));
        assert!(truncated);
    }
}
