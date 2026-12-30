//! The recording [`TelegramSender`] the control plane's tests read replies from.
//!
//! Shared by the integration suites and the crate's own unit tests, each of which uses its own part.
#![allow(dead_code)]

use std::sync::{Arc, Mutex as StdMutex};

use async_trait::async_trait;
use tddy_telegram_api::api::{InlineKeyboardRows, RecordedHtmlMessage, TelegramSender};

/// `(chat_id, text, inline_keyboard: label + callback_data per button)` — one recorded outbound Telegram message.
pub type RecordedMessage = (i64, String, InlineKeyboardRows);

/// Test-only sender that records `(chat_id, text)` for assertions (no network I/O).
///
/// Optional inline keyboard labels per row are stored for session-control harness tests.
#[derive(Clone)]
pub struct InMemoryTelegramSender {
    messages: Arc<StdMutex<Vec<RecordedMessage>>>,
    html_messages: Arc<StdMutex<Vec<RecordedHtmlMessage>>>,
}

impl Default for InMemoryTelegramSender {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryTelegramSender {
    pub fn new() -> Self {
        Self {
            messages: Arc::new(StdMutex::new(Vec::new())),
            html_messages: Arc::new(StdMutex::new(Vec::new())),
        }
    }

    /// Backward-compatible view: chat id and text only (ignores inline keyboards).
    pub fn recorded(&self) -> Vec<(i64, String)> {
        self.messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .iter()
            .map(|(id, text, _)| (*id, text.clone()))
            .collect()
    }

    /// Full recording including inline keyboard (row-major: label + callback_data per button).
    pub fn recorded_with_keyboards(&self) -> Vec<RecordedMessage> {
        self.messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .clone()
    }

    /// Every message sent in HTML parse mode, in send order. Kept apart from [`Self::recorded`],
    /// which is plain text: a test asserting on markup must not match a plain message that happens
    /// to contain the same characters.
    pub fn recorded_html(&self) -> Vec<RecordedHtmlMessage> {
        self.html_messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .clone()
    }

    pub fn len(&self) -> usize {
        self.messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait]
impl TelegramSender for InMemoryTelegramSender {
    async fn send_message(&self, chat_id: i64, text: &str) -> anyhow::Result<()> {
        self.messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .push((chat_id, text.to_string(), Vec::new()));
        Ok(())
    }

    async fn send_message_with_keyboard(
        &self,
        chat_id: i64,
        text: &str,
        inline_keyboard: InlineKeyboardRows,
    ) -> anyhow::Result<()> {
        log::debug!(
            target: "tddy_daemon::telegram",
            "InMemoryTelegramSender: send_message_with_keyboard chat_id={} text_len={} keyboard_rows={}",
            chat_id,
            text.len(),
            inline_keyboard.len()
        );
        self.messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .push((chat_id, text.to_string(), inline_keyboard));
        Ok(())
    }

    async fn send_html_message(
        &self,
        chat_id: i64,
        html: &str,
        silent: bool,
    ) -> anyhow::Result<()> {
        self.html_messages
            .lock()
            .expect("InMemoryTelegramSender mutex")
            .push(RecordedHtmlMessage {
                chat_id,
                html: html.to_string(),
                silent,
            });
        Ok(())
    }
}
