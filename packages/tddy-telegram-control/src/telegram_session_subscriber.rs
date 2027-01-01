//! Telegram as the daemon's operator channel: the shared hooks the daemon wires once, and the
//! [`OperatorChannel`] through which a session's presenter events and its attention-worthy
//! notifications reach a chat.
//!
//! PRD `docs/ft/daemon/telegram-notifications.md`, and
//! `docs/ft/daemon/session-notifications.md` (FR2, FR3, FR7).
//!
//! Neither loop that feeds the channel is here. The presenter observer — connect, stream, publish
//! to the notification bus — runs whether or not Telegram is configured, so it lives behind the
//! interface's presenter-observer port; the bus registers the channel through its own
//! operator-channel subscriber.
//!
//! The module keeps its name from before the observer loop left it; it subscribes to nothing
//! itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Mutex;

use tddy_daemon_kernel_api::api::operator_channel::OperatorChannel;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_service_interface::gen::ServerMessage;

use crate::agent_notification_telegram::AgentNotificationTelegram;
use crate::question_alert::QuestionAlert;
use crate::telegram_notifier::{TelegramSender, TelegramSessionWatcher};
use tddy_daemon_kernel_config::DaemonConfig;

pub use crate::api::PENDING_QUESTION_ALERT_GRACE_PERIOD;

/// Per-session dedupe of already-delivered notification text.
///
/// The bus publishes every reported status so an indicator can stay alive; a subscriber that
/// turns each one into a message must suppress the repeats itself. Keyed by session so two
/// sessions reporting the same thing are two notifications, not one. The chat-side state is
/// this crate's own: it lived in the session-activity crate when the bus and the channel
/// were one daemon, and stays with the channel that reads it.
#[derive(Default)]
pub struct LastDeliveredPerSession {
    last: StdMutex<HashMap<String, String>>,
}

impl LastDeliveredPerSession {
    /// Records `text` as the session's most recent delivery and answers whether it differs
    /// from the one before it — i.e. whether this notification is worth sending.
    pub fn record_and_is_new(&self, session_id: &str, text: &str) -> bool {
        let mut last = match self.last.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                // A poisoned dedupe map would otherwise suppress every later notification
                // for every session; recovering it costs at most one repeated message.
                log::warn!(
                    target: "tddy_daemon::session_notifications",
                    "notification dedupe map was poisoned; recovering it"
                );
                poisoned.into_inner()
            }
        };
        let previous = last.insert(session_id.to_string(), text.to_string());
        previous.as_deref() != Some(text)
    }
}

/// Shared handles for Telegram + watcher; installed as the daemon's operator channel, and used by
/// the Telegram-started spawn path the same way.
pub struct TelegramDaemonHooks {
    pub config: DaemonConfig,
    pub sender: Arc<dyn TelegramSender + Send + Sync>,
    pub watcher: Arc<Mutex<TelegramSessionWatcher>>,
    /// Last notification text sent per session: the bus re-publishes an unchanged status so an
    /// indicator stays alive, and a chat must not receive the repeats.
    last_alerted: LastDeliveredPerSession,
    /// The pending questions held alerts wait on, by (session, request): an entry is removed
    /// when its session settles a question or when its held alert is sent.
    held_questions: Arc<StdMutex<HashMap<(String, String), ()>>>,
    /// How long a pending-question alert is held; see
    /// [`PENDING_QUESTION_ALERT_GRACE_PERIOD`].
    pending_question_alert_grace_period: Duration,
}

impl TelegramDaemonHooks {
    /// Hooks over `config`, `sender` and `watcher`, with no notification sent yet.
    pub fn new(
        config: DaemonConfig,
        sender: Arc<dyn TelegramSender + Send + Sync>,
        watcher: Arc<Mutex<TelegramSessionWatcher>>,
    ) -> Self {
        Self {
            config,
            sender,
            watcher,
            last_alerted: LastDeliveredPerSession::default(),
            held_questions: Arc::new(StdMutex::new(HashMap::new())),
            pending_question_alert_grace_period: PENDING_QUESTION_ALERT_GRACE_PERIOD,
        }
    }

    /// Hooks holding pending-question alerts for `grace_period` instead of the default — the
    /// seam a test drives the hold through (with a paused clock), never a shorter real wait.
    #[must_use]
    pub fn with_pending_question_alert_grace_period(mut self, grace_period: Duration) -> Self {
        self.pending_question_alert_grace_period = grace_period;
        self
    }

    /// Whether the daemon's `telegram:` block is present and switched on.
    fn enabled(&self) -> bool {
        self.config.telegram.as_ref().is_some_and(|tg| tg.enabled)
    }

    /// Who a notification for `session_id` goes to, or `None` when it goes to nobody.
    ///
    /// Chats explicitly tracking this session take priority: a session started or entered from
    /// Telegram routes only to that operator (the same targeting the workflow keyboards use). When
    /// no chat tracks it — a claude-cli session started from the web UI or `claude` directly — the
    /// daemon's configured broadcast list gets it, so activity alerts still reach operators.
    async fn recipients_of(&self, session_id: &str) -> Option<Vec<i64>> {
        resolve_recipients(&self.config, &self.watcher, session_id).await
    }

    /// Send `notification`'s text to each of `chat_ids`, failing with how many it missed.
    ///
    /// The bus owns the copy: the text is sent exactly as it was published, so a chat message and
    /// the drawer's tooltip read the same sentence.
    async fn send_to_every_chat(
        &self,
        chat_ids: Vec<i64>,
        notification: &SessionNotification,
    ) -> anyhow::Result<()> {
        let total = chat_ids.len();
        let mut failed = 0_usize;
        for chat_id in chat_ids {
            if let Err(e) = self.sender.send_message(chat_id, &notification.text).await {
                failed += 1;
                log::warn!(
                    target: "tddy_daemon::telegram",
                    "send_message failed chat_id={} session_id={}: {e:#}",
                    chat_id,
                    notification.session_id
                );
            }
        }
        if failed > 0 {
            // Reported without the underlying error text, which is already logged above and can
            // carry request details a notification path has no business repeating.
            anyhow::bail!("telegram send failed for {failed} of {total} chat(s)");
        }
        Ok(())
    }

    /// Hold what a session is asking for the grace period, then tell the chats — one message
    /// per request, and only if the question is still pending when the period ends.
    ///
    /// The bus publishes an unchanged question again, as it does a status, so the request is
    /// recorded before anything is held and a repeat holds nothing twice. The record is keyed
    /// by the request, apart from the texts of status notifications, which share the same
    /// per-session memory. While held, a notification that settles the session's question
    /// (see [`settles_a_pending_question`]) removes the hold, and the alert is never sent:
    /// the harness settled its own prompt, so it was never waiting on a person.
    async fn alert_pending_question(
        &self,
        notification: &SessionNotification,
    ) -> anyhow::Result<()> {
        let Some(question) = notification.question.as_ref() else {
            return Ok(());
        };
        if QuestionAlert::render(notification).is_none() {
            return Ok(());
        };
        if !self.last_alerted.record_and_is_new(
            &notification.session_id,
            &format!("question:{}", question.request_id),
        ) {
            log::debug!(
                target: "tddy_daemon::telegram",
                "pending question already alerted — no alert session_id={}",
                notification.session_id
            );
            return Ok(());
        }
        self.held_questions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(
                (notification.session_id.clone(), question.request_id.clone()),
                (),
            );
        let held = Arc::clone(&self.held_questions);
        let config = self.config.clone();
        let sender = Arc::clone(&self.sender);
        let watcher = Arc::clone(&self.watcher);
        let notification = notification.clone();
        let request_id = question.request_id.clone();
        let grace_period = self.pending_question_alert_grace_period;
        tokio::spawn(async move {
            tokio::time::sleep(grace_period).await;
            let still_pending = {
                let mut held = held.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                held.remove(&(notification.session_id.clone(), request_id.clone()))
                    .is_some()
            };
            if !still_pending {
                return;
            }
            if let Err(e) =
                deliver_pending_question(&config, &sender, &watcher, &notification).await
            {
                log::warn!(
                    target: "tddy_daemon::telegram",
                    "held pending-question alert failed for session {}: {e:#}",
                    notification.session_id
                );
            }
        });
        Ok(())
    }

    /// Drop the held alert for `session_id`: its question was settled before the grace period
    /// ended, so no chat is told about it.
    fn cancel_held_question(&self, session_id: &str) {
        self.held_questions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|(held_session, _), _| held_session != session_id);
    }

    /// Whether a pending-question alert for `session_id` is currently held.
    fn holds_a_question_for(&self, session_id: &str) -> bool {
        self.held_questions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .keys()
            .any(|(held_session, _)| held_session == session_id)
    }
}

/// Who a notification for `session_id` goes to, or `None` when it goes to nobody.
///
/// Chats explicitly tracking this session take priority: a session started or entered from
/// Telegram routes only to that operator (the same targeting the workflow keyboards use). When
/// no chat tracks it — a claude-cli session started from the web UI or `claude` directly — the
/// daemon's configured broadcast list gets it, so activity alerts still reach operators.
async fn resolve_recipients(
    config: &DaemonConfig,
    watcher: &Mutex<TelegramSessionWatcher>,
    session_id: &str,
) -> Option<Vec<i64>> {
    let tracked_chat_ids = watcher.lock().await.chats_tracking_session(session_id);
    // `None` means the tracking map could not be read, which is not the same as "nobody claimed
    // this session". Broadcasting on an unknown would announce a session one operator had
    // claimed to every configured chat, so an unreadable map sends nothing at all.
    let Some(tracked_chat_ids) = tracked_chat_ids else {
        log::error!(
            target: "tddy_daemon::telegram",
            "tracked chats unreadable for session_id={session_id} — no alert sent"
        );
        return None;
    };
    let broadcast_chat_ids = config
        .telegram
        .as_ref()
        .filter(|tg| tg.enabled)
        .map(|tg| tg.chat_ids.clone())
        .unwrap_or_default();
    let (chat_ids, routing) = if tracked_chat_ids.is_empty() {
        (broadcast_chat_ids, "configured_broadcast")
    } else {
        (tracked_chat_ids, "tracked")
    };
    if chat_ids.is_empty() {
        log::debug!(
            target: "tddy_daemon::telegram",
            "no chats tracking session_id={session_id} and no configured chat_ids — no alert"
        );
        return None;
    }
    log::info!(
        target: "tddy_daemon::telegram",
        "sending session notification session_id={session_id} routing={routing} chats={}",
        chat_ids.len()
    );
    Some(chat_ids)
}

/// Send `messages` to each of `chat_ids`, in order, in Telegram's HTML mode, loudly, failing
/// with how many chats it missed. A chat that refuses one message is sent none of the rest: the
/// tail of a split question set without its head is worse than none.
async fn send_html_to_every_chat(
    sender: &dyn TelegramSender,
    chat_ids: Vec<i64>,
    session_id: &str,
    messages: &[String],
) -> anyhow::Result<()> {
    let total = chat_ids.len();
    let mut failed = 0_usize;
    for chat_id in chat_ids {
        for html in messages {
            if let Err(e) = sender.send_html_message(chat_id, html, false).await {
                failed += 1;
                log::warn!(
                    target: "tddy_daemon::telegram",
                    "send_html_message failed chat_id={chat_id} session_id={session_id}: {e:#}"
                );
                break;
            }
        }
    }
    if failed > 0 {
        anyhow::bail!("telegram send failed for {failed} of {total} chat(s)");
    }
    Ok(())
}

/// Send the held alert for `notification` to its session's chats, rendering it as it was when
/// it was published.
async fn deliver_pending_question(
    config: &DaemonConfig,
    sender: &Arc<dyn TelegramSender + Send + Sync>,
    watcher: &Mutex<TelegramSessionWatcher>,
    notification: &SessionNotification,
) -> anyhow::Result<()> {
    let Some(alert) = QuestionAlert::render(notification) else {
        return Ok(());
    };
    let Some(chat_ids) = resolve_recipients(config, watcher, &notification.session_id).await else {
        return Ok(());
    };
    send_html_to_every_chat(
        sender.as_ref(),
        chat_ids,
        &notification.session_id,
        alert.messages(),
    )
    .await
}

/// Whether `notification` says its session's pending question is settled: the agent moved on
/// (its tool is running, a new turn started, the turn finished, the session ended or became
/// active again), so the prompt it was waiting on was answered — by its harness's own policy,
/// an orchestrator, or a person at its terminal — without this channel's help. A still-waiting
/// report (`WaitingForInput`, with or without the question it carries) settles nothing.
fn settles_a_pending_question(notification: &SessionNotification) -> bool {
    match notification.source {
        SessionNotificationSource::SessionEnded
        | SessionNotificationSource::BecameActive
        | SessionNotificationSource::AgentToolCall => true,
        SessionNotificationSource::ActivityStatus => matches!(
            notification.activity_status.as_deref(),
            Some("ExecutingTool" | "Running" | "Started" | "Done" | "Ended")
        ),
        _ => false,
    }
}

#[async_trait]
impl OperatorChannel for TelegramDaemonHooks {
    fn id(&self) -> &'static str {
        tddy_telegram_api::api::TELEGRAM_INTEGRATION_ID
    }

    async fn on_presenter_event(
        &self,
        session_id: &str,
        event: &ServerMessage,
    ) -> anyhow::Result<()> {
        let mut guard = self.watcher.lock().await;
        guard
            .on_server_message(&self.config, self.sender.as_ref(), session_id, event)
            .await
    }

    /// Telegram's interest in the notification bus.
    ///
    /// It takes attention-worthy events from the activity-status path, the agent's own words and
    /// a claude-cli session's pending question, and nothing else. Two exclusions carry the design
    /// (PRD FR7):
    ///
    /// - **`Activity` is declined.** The indicator feed is why that kind exists; sending it to a
    ///   chat would turn every tool call into a message.
    /// - **`Presenter` is declined.** A workflow session's elicitations already reach Telegram
    ///   through [`Self::on_presenter_event`], with their inline keyboards, per-chat FIFO and
    ///   tracked-session gate. Taking them here as well would send each one twice.
    ///
    /// The status notification that follows a pending question is declined too: the question
    /// already told the operator, so the generic "needs your input" would say it twice.
    ///
    /// One activity class is taken despite the first exclusion: a notification that settles a
    /// question whose alert is currently held, so the hold can be dropped before it is sent.
    /// It is consumed by [`Self::on_notification`] and reaches no chat itself.
    fn wants_notification(&self, notification: &SessionNotification) -> bool {
        if !self.enabled() {
            return false;
        }
        if settles_a_pending_question(notification)
            && self.holds_a_question_for(&notification.session_id)
        {
            return true;
        }
        notification.kind == SessionNotificationKind::AttentionRequired
            && match notification.source {
                SessionNotificationSource::PendingQuestion => true,
                SessionNotificationSource::ActivityStatus => notification.question.is_none(),
                SessionNotificationSource::Agent => true,
                // The end of a session is for its orchestrator's inbox, not a chat.
                SessionNotificationSource::SessionEnded => false,
                // A key passphrase is answered only where it can be encrypted for the host: the
                // inbox and the Desktop, never a chat (`#key-unlock` 2/7).
                SessionNotificationSource::PendingPassphrase => false,
                // A message between sessions is for its recipient's inbox (`#activity-wake` 5/5).
                SessionNotificationSource::Message => false,
                // A trunk commit is its orchestrator's own activity (`#orchestra` 5/9).
                SessionNotificationSource::TrunkCommit => false,
                // A queue move is its owner's own activity (`#workqueue` 8/14).
                SessionNotificationSource::WorkQueue => false,
                // A PR change is its subscriber's own activity.
                SessionNotificationSource::GithubPr => false,
                SessionNotificationSource::CodebaseConnection => false,
                // A stalled hook relay is read in the drawer and by the session's watchers.
                SessionNotificationSource::HookRelay => false,
                SessionNotificationSource::Host => false,
                // An idle/active transition is machine signal (`#automations` 1/4).
                SessionNotificationSource::BecameIdle | SessionNotificationSource::BecameActive => {
                    false
                }
                SessionNotificationSource::AgentToolCall | SessionNotificationSource::Presenter => {
                    false
                }
                // A captured agent is the operator's to look at (`#hard-stop` 2/5).
                SessionNotificationSource::AgentCaptured => true,
            }
    }

    async fn on_notification(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        if notification.source == SessionNotificationSource::PendingQuestion {
            return self.alert_pending_question(notification).await;
        }
        if settles_a_pending_question(notification) {
            self.cancel_held_question(&notification.session_id);
            // A settling activity is the agent working again, not news for a chat; the one
            // attention-worthy settler, `Done`, falls through and is told as it always was.
            // A session end is likewise only consumed here, never sent (see `wants_notification`).
            if notification.kind == SessionNotificationKind::Activity
                || notification.source == SessionNotificationSource::SessionEnded
            {
                return Ok(());
            }
        }
        // An agent's notification is an event of its own, so two identical ones are both delivered;
        // only a re-published status is de-duplicated.
        let from_agent = AgentNotificationTelegram::render(notification);
        if from_agent.is_none()
            && !self
                .last_alerted
                .record_and_is_new(&notification.session_id, &notification.text)
        {
            log::debug!(
                target: "tddy_daemon::telegram",
                "session notification unchanged — no alert session_id={}",
                notification.session_id
            );
            return Ok(());
        }
        let Some(chat_ids) = self.recipients_of(&notification.session_id).await else {
            return Ok(());
        };
        match from_agent {
            Some(telegram) => telegram.send_to(self.sender.as_ref(), &chat_ids).await,
            None => self.send_to_every_chat(chat_ids, notification).await,
        }
    }
}
