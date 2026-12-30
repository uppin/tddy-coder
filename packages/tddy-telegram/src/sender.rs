//! The Telegram transport: the [`TelegramSender`] port, its teloxide
//! implementation, and the daemon's startup/shutdown announcement.
//!
//! Split out of `tddy_daemon::telegram_notifier` at the seam between **transport** and **policy**.
//! Everything here knows how to put bytes on the Telegram Bot API and nothing about when to; the
//! `TelegramSessionWatcher` left behind knows when and nothing about how. That is why this half
//! could leave `tddy-daemon` while the other half could not — see the crate docs.
//!
//! Moved verbatim. The `log` targets still read `tddy_daemon::telegram` on purpose: an
//! operator-facing log filter is an observable interface, and renaming it would be a behaviour
//! change rather than a relocation.

use async_trait::async_trait;
use teloxide::payloads::SendMessageSetters;
use teloxide::prelude::*;
use teloxide::requests::Requester;
use teloxide::types::{ChatId, InlineKeyboardButton, InlineKeyboardMarkup, ParseMode};

use tddy_daemon_kernel_config::DaemonConfig;

pub use crate::api::{InlineKeyboardRows, RecordedHtmlMessage, TelegramSender};

/// Send a plain-text Telegram message using teloxide (production path; tests use [`TelegramSender`]).
pub async fn send_telegram_via_teloxide(
    bot: &Bot,
    chat_id: ChatId,
    text: &str,
) -> anyhow::Result<()> {
    log::info!(
        target: "tddy_daemon::telegram",
        "send_telegram_via_teloxide: dispatching send_message chat_id={:?} text_len={}",
        chat_id,
        text.len()
    );
    bot.send_message(chat_id, text.to_string())
        .await
        .map_err(|e| anyhow::anyhow!("telegram send_message failed: {e}"))?;
    log::debug!(
        target: "tddy_daemon::telegram",
        "send_telegram_via_teloxide: send completed chat_id={:?}",
        chat_id
    );
    Ok(())
}

/// Production [`TelegramSender`] using teloxide [`Bot`].
pub struct TeloxideSender {
    bot: Bot,
}

impl TeloxideSender {
    pub fn new(bot: Bot) -> Self {
        Self { bot }
    }

    pub fn from_bot_token(token: impl Into<String>) -> Self {
        Self {
            bot: Bot::new(token.into()),
        }
    }
}

#[async_trait]
impl TelegramSender for TeloxideSender {
    async fn send_message(&self, chat_id: i64, text: &str) -> anyhow::Result<()> {
        send_telegram_via_teloxide(&self.bot, ChatId(chat_id), text).await
    }

    async fn send_message_with_keyboard(
        &self,
        chat_id: i64,
        text: &str,
        inline_keyboard: InlineKeyboardRows,
    ) -> anyhow::Result<()> {
        send_telegram_with_inline_keyboard(&self.bot, ChatId(chat_id), text, inline_keyboard).await
    }

    async fn send_html_message(
        &self,
        chat_id: i64,
        html: &str,
        silent: bool,
    ) -> anyhow::Result<()> {
        self.bot
            .send_message(ChatId(chat_id), html.to_string())
            .parse_mode(ParseMode::Html)
            .disable_notification(silent)
            .await
            .map_err(|e| anyhow::anyhow!("telegram send_message (html) failed: {e}"))?;
        Ok(())
    }
}

/// Send a text message with an inline keyboard (production path).
pub async fn send_telegram_with_inline_keyboard(
    bot: &Bot,
    chat_id: ChatId,
    text: &str,
    rows: InlineKeyboardRows,
) -> anyhow::Result<()> {
    log::info!(
        target: "tddy_daemon::telegram",
        "send_telegram_with_inline_keyboard: chat_id={:?} text_len={} rows={}",
        chat_id,
        text.len(),
        rows.len()
    );
    let keyboard: Vec<Vec<InlineKeyboardButton>> = rows
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|(label, data)| InlineKeyboardButton::callback(label, data))
                .collect()
        })
        .collect();
    let markup = InlineKeyboardMarkup::new(keyboard);
    bot.send_message(chat_id, text.to_string())
        .reply_markup(markup)
        .await
        .map_err(|e| anyhow::anyhow!("telegram send_message with keyboard failed: {e}"))?;
    Ok(())
}

/// Send the same lifecycle message to every configured chat (startup / shutdown).
pub async fn send_daemon_lifecycle_message<S: TelegramSender + ?Sized>(
    config: &DaemonConfig,
    sender: &S,
    text: &str,
) -> anyhow::Result<()> {
    let Some(tg) = config.telegram.as_ref() else {
        return Ok(());
    };
    if !tg.enabled {
        return Ok(());
    }
    for &cid in &tg.chat_ids {
        sender.send_message(cid, text).await?;
    }
    Ok(())
}
