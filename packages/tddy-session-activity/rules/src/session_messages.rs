//! What a message between sessions may hold.

/// The longest a message's text may be, in bytes: 8 KiB.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024;

/// Refuse a message `text` that is empty or longer than [`MAX_MESSAGE_BYTES`], saying what to send
/// instead.
pub fn refuse_a_bad_message_text(text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err(
            "a message needs a text: give PostSessionMessage the message to send".to_string(),
        );
    }
    if text.len() > MAX_MESSAGE_BYTES {
        return Err(format!(
            "a message is at most 8 KiB ({MAX_MESSAGE_BYTES} bytes), not {} — send less, or split it",
            text.len()
        ));
    }
    Ok(())
}
