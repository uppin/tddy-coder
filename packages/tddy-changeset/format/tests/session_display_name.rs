//! The rules every writer applies to a requested session name.
//!
//! Feature doc: docs/ft/web/session-drawer.md § Session names.

use pretty_assertions::assert_eq;
use tddy_changeset_format::session_display_name::{
    normalize_display_name, DisplayNameError, DISPLAY_NAME_MAX_CHARS,
};

#[test]
fn a_name_is_recorded_without_its_surrounding_whitespace() {
    // When / Then
    assert_eq!(
        normalize_display_name("  Fix the login flow \n"),
        Ok(Some("Fix the login flow".to_string()))
    );
}

#[test]
fn an_empty_or_blank_name_is_no_name() {
    // When / Then
    assert_eq!(
        (normalize_display_name(""), normalize_display_name(" \t ")),
        (Ok(None), Ok(None))
    );
}

#[test]
fn the_limit_counts_characters_not_bytes() {
    // Given a name of exactly the maximum length in two-byte characters
    let at_the_limit = "é".repeat(DISPLAY_NAME_MAX_CHARS);

    // When / Then it is kept whole
    assert_eq!(
        normalize_display_name(&at_the_limit),
        Ok(Some(at_the_limit.clone()))
    );
}

#[test]
fn a_name_over_the_limit_is_refused_naming_both_lengths() {
    // Given
    let over = "x".repeat(DISPLAY_NAME_MAX_CHARS + 1);

    // When
    let refused = normalize_display_name(&over).unwrap_err();

    // Then it is refused rather than cut, and the refusal says by how much
    assert_eq!(
        refused,
        DisplayNameError::TooLong {
            chars: DISPLAY_NAME_MAX_CHARS + 1,
            max: DISPLAY_NAME_MAX_CHARS
        }
    );
    let message = refused.to_string();
    assert!(
        message.contains("81") && message.contains("80"),
        "{message}"
    );
}

#[test]
fn a_name_is_one_line() {
    // When / Then — a control character inside the name is refused, not cleaned
    assert_eq!(
        (
            normalize_display_name("Fix the\nlogin flow"),
            normalize_display_name("Fix\tthe login flow"),
        ),
        (
            Err(DisplayNameError::ControlCharacter),
            Err(DisplayNameError::ControlCharacter)
        )
    );
}
