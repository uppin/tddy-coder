//! The page a follow tool answers, and the encoding of its `cursor` and `limit`.

use serde::{Deserialize, Serialize};

/// The page size a call without a `limit` gets.
pub const FOLLOW_PAGE_DEFAULT: usize = 50;
/// The most items one page holds.
pub const FOLLOW_PAGE_MAX: usize = 200;

/// One page of a follow tool's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowPage<T> {
    pub items: Vec<T>,
    /// Pass back as `cursor` to continue; for activity, also what to poll from later.
    pub next_cursor: String,
    pub has_more: bool,
    /// Set when the `limit` asked for was above [`FOLLOW_PAGE_MAX`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clamped_to: Option<usize>,
}

/// The page size `limit` asks for, and the maximum it was clamped to when it asked for more.
pub fn page_size(limit: Option<usize>) -> (usize, Option<usize>) {
    match limit {
        None | Some(0) => (FOLLOW_PAGE_DEFAULT, None),
        Some(n) if n > FOLLOW_PAGE_MAX => (FOLLOW_PAGE_MAX, Some(FOLLOW_PAGE_MAX)),
        Some(n) => (n, None),
    }
}

/// `cursor` as a position, or `None` for the start (empty). A cursor that is not a decimal position
/// is refused: it is not something a page ever returned.
pub fn parse_cursor(cursor: &str) -> Result<Option<u64>, String> {
    let cursor = cursor.trim();
    if cursor.is_empty() {
        return Ok(None);
    }
    cursor.parse::<u64>().map(Some).map_err(|_| {
        format!("invalid cursor {cursor:?}: pass back the next_cursor a page returned, or leave it empty")
    })
}
