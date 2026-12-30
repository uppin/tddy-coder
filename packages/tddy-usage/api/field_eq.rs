//! A string predicate on one field of a JSON value.

use serde::{Deserialize, Serialize};

use super::FieldPath;

/// A line counts only when the value at `field` is the string `equals`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldEq {
    pub field: FieldPath,
    pub equals: String,
}

impl FieldEq {
    /// Whether the value at `field` of `value` is the string `equals`.
    pub fn holds_for(&self, value: &serde_json::Value) -> bool {
        self.field
            .lookup(value)
            .and_then(serde_json::Value::as_str)
            .is_some_and(|actual| actual == self.equals)
    }
}
