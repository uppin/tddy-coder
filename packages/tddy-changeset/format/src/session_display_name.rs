//! The rule a session's name is held to.
//!
//! Every writer goes through [`normalize_display_name`], so `.session.yaml`'s `display_name` only
//! ever holds a trimmed, non-empty, single-line name of at most [`DISPLAY_NAME_MAX_CHARS`]
//! characters, and an empty name means "unnamed" rather than a name of nothing.
//!
//! Feature doc: docs/ft/web/session-drawer.md § Session names.

/// The longest name a session may be given, in characters (not bytes). Long enough for a sentence
/// naming the work, short enough to fit a drawer row and a Telegram alert's first line.
pub const DISPLAY_NAME_MAX_CHARS: usize = 80;

/// Why a requested name cannot be recorded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DisplayNameError {
    #[error("a session name is at most {max} characters; this one has {chars}")]
    TooLong { chars: usize, max: usize },
    #[error("a session name is one line: it may not contain a control character")]
    ControlCharacter,
}

/// `raw` as a session's recorded name: trimmed, and `None` when nothing is left — an empty name
/// clears the session's name. A name longer than [`DISPLAY_NAME_MAX_CHARS`] characters once trimmed,
/// or with a control character (a newline, a tab) inside it, is refused rather than cut or cleaned:
/// the caller learns the name they asked for is not the one that would be shown.
pub fn normalize_display_name(raw: &str) -> Result<Option<String>, DisplayNameError> {
    let name = raw.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if name.chars().any(char::is_control) {
        return Err(DisplayNameError::ControlCharacter);
    }
    let chars = name.chars().count();
    if chars > DISPLAY_NAME_MAX_CHARS {
        return Err(DisplayNameError::TooLong {
            chars,
            max: DISPLAY_NAME_MAX_CHARS,
        });
    }
    Ok(Some(name.to_string()))
}
