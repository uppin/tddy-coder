//! What a suite reads back from the recording sender: the replies one chat received.

use tddy_telegram_control::telegram_session_control::CapturedTelegramMessage;

use super::in_memory_sender::InMemoryTelegramSender;

pub fn collect_outbound_messages(
    sender: &InMemoryTelegramSender,
    chat_id: i64,
) -> Vec<CapturedTelegramMessage> {
    log::debug!(
        target: "tddy_daemon::telegram_session_control",
        "collect_outbound_messages: chat_id={}",
        chat_id
    );
    sender
        .recorded_with_keyboards()
        .into_iter()
        .filter(|(cid, _, _)| *cid == chat_id)
        .map(|(chat_id, text, inline_keyboard)| CapturedTelegramMessage {
            chat_id,
            text,
            inline_keyboard,
        })
        .collect()
}
