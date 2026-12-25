//! The interface of `tddy-telegram`: pure port traits, value types, and constants.
//!
//! No stateful coordinators, no `teloxide` client, no disk I/O, and no dependency on
//! `tddy-service`.

use async_trait::async_trait;

/// Telegram's id on the integration status board.
pub const TELEGRAM_INTEGRATION_ID: &str = "telegram";

/// Row-major inline keyboard for Telegram: each row is `(button label, callback_data)`.
pub type InlineKeyboardRows = Vec<Vec<(String, String)>>;

#[async_trait]
pub trait TelegramSender: Send + Sync {
    async fn send_message(&self, chat_id: i64, text: &str) -> anyhow::Result<()>;

    /// Send a message with an inline keyboard (`callback_data` per Telegram Bot API, max 64 bytes each).
    async fn send_message_with_keyboard(
        &self,
        chat_id: i64,
        text: &str,
        inline_keyboard: InlineKeyboardRows,
    ) -> anyhow::Result<()>;

    /// Send `html` in Telegram's HTML parse mode. `silent` sets `disable_notification`, so the chat
    /// receives the message without a sound.
    ///
    /// The caller owns the markup: `html` must already be within Telegram's tag subset and its
    /// 4,096-byte limit, because the Bot API rejects the whole message otherwise.
    async fn send_html_message(&self, chat_id: i64, html: &str, silent: bool)
        -> anyhow::Result<()>;
}

/// One message `InMemoryTelegramSender` was asked to send in HTML parse mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedHtmlMessage {
    pub chat_id: i64,
    pub html: String,
    /// Whether it was sent with `disable_notification`.
    pub silent: bool,
}

/// Asks Telegram who the bot is — the check that tells a working token from a revoked one before
/// any message is due.
#[async_trait]
pub trait BotIdentity: Send + Sync {
    async fn check_identity(&self) -> anyhow::Result<()>;
}
