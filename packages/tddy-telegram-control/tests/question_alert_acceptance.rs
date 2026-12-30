//! What a claude-cli session is asking, as Telegram tells the operator: a permission names the tool
//! and its input, a question lists its options, each is sent once per request, and the generic
//! "needs your input" alert does not follow for the same prompt; a question set too long for one
//! message is split (`#home-inbox` 3/8).
//!
//! PRD `docs/ft/daemon/1-WIP/PRD-2026-10-25-elicitation-content.md`. The path under test is the real
//! one from the operator channel onwards: notifications are offered to Telegram's channel as the
//! bus's subscriber would offer them, and the assertions read what an in-memory Bot API was
//! asked to send.

#[path = "support/in_memory_sender.rs"]
mod in_memory_sender;

use in_memory_sender::InMemoryTelegramSender;
use std::sync::{Arc, Mutex as StdMutex};

use tddy_daemon_kernel_api::api::operator_channel::OperatorChannel;
use tddy_daemon_kernel_api::api::session_notification::{
    QuestionNotice, QuestionNoticeItem, QuestionNoticeOption, SessionNotification,
    SessionNotificationKind, SessionNotificationSource,
};
use tddy_daemon_kernel_config::{DaemonConfig, TelegramConfig};
use tddy_telegram_api::api::RecordedHtmlMessage;
use tddy_telegram_control::active_elicitation::ActiveElicitationCoordinator;
use tddy_telegram_control::telegram_notifier::{TelegramSender, TelegramSessionWatcher};
use tddy_telegram_control::telegram_session_subscriber::TelegramDaemonHooks;
use tddy_telegram_control::telegram_tracked_session::TelegramTrackedSessionCoordinator;

const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000601";
const LABEL: &str = "my-feature-branch";
const BROADCAST_CHAT: i64 = 222;

// ---------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------

/// A `PendingQuestion` notification, as `ReportSessionStatus` publishes it for a session of
/// [`SESSION_ID`]. Bare, it is a permission to run `cargo publish`.
struct QuestionNotificationBuilder {
    notification: SessionNotification,
}

fn a_permission_request() -> QuestionNotificationBuilder {
    QuestionNotificationBuilder {
        notification: SessionNotification {
            session_id: SESSION_ID.to_string(),
            os_user: "ada".to_string(),
            label: LABEL.to_string(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::PendingQuestion,
            text: format!("Session {LABEL} asks for a permission"),
            agent: None,
            question: Some(QuestionNotice {
                request_id: "request-1".to_string(),
                kind: "permission".to_string(),
                tool_name: "Bash".to_string(),
                summary: "cargo publish".to_string(),
                questions: Vec::new(),
            }),
            at_unix_ms: 1_761_000_000_000,
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            captured: None,
            passphrase: None,
        },
    }
}

fn a_question_about_the_language() -> QuestionNotificationBuilder {
    a_permission_request().with_question(QuestionNotice {
        request_id: "request-3".to_string(),
        kind: "select".to_string(),
        tool_name: "AskUserQuestion".to_string(),
        summary: "Which language should the service use?".to_string(),
        questions: vec![QuestionNoticeItem {
            header: "Language".to_string(),
            question: "Which language should the service use?".to_string(),
            options: vec![
                an_option("Rust", "Memory safe, fast"),
                an_option("Go", "Simple to deploy"),
            ],
            multi_select: false,
        }],
    })
}

fn an_option(label: &str, description: &str) -> QuestionNoticeOption {
    QuestionNoticeOption {
        label: label.to_string(),
        description: description.to_string(),
    }
}

impl QuestionNotificationBuilder {
    fn with_question(mut self, question: QuestionNotice) -> Self {
        self.notification.question = Some(question);
        self
    }

    /// A different request: another id, another command.
    fn with_id_and_command(mut self, request_id: &str, command: &str) -> Self {
        let question = self
            .notification
            .question
            .as_mut()
            .expect("a permission request carries its question");
        question.request_id = request_id.to_string();
        question.summary = command.to_string();
        self
    }

    /// The `ActivityStatus` notification the follow-up `Notification` hook raises for the same
    /// prompt: the generic sentence, carrying the question it belongs to.
    fn followed_by_its_needs_input_status(self) -> SessionNotification {
        SessionNotification {
            source: SessionNotificationSource::ActivityStatus,
            text: format!(
                "🔔 Session {LABEL}: Claude Code needs your input (permission, question, or your next prompt)."
            ),
            ..self.notification
        }
    }

    /// The `ExecutingTool` activity the same session publishes once the tool it asked permission
    /// for is actually running — the prompt was settled without a person (an allow-list, an
    /// auto-review, or a quick terminal answer) and the session has moved on.
    fn resolved_by_its_tool_running(self) -> SessionNotification {
        SessionNotification {
            kind: SessionNotificationKind::Activity,
            source: SessionNotificationSource::ActivityStatus,
            text: format!("Session {LABEL}: agent is running a tool"),
            question: None,
            activity_status: Some("ExecutingTool".to_string()),
            ..self.notification
        }
    }

    fn build(self) -> SessionNotification {
        self.notification
    }
}

/// A daemon whose operator channel is Telegram's, broadcasting to one configured chat —
/// no chat tracks the session, so the configured list is who receives it.
struct ADaemonWithTelegram {
    channel: Arc<TelegramDaemonHooks>,
    bot_api: Arc<InMemoryTelegramSender>,
}

impl ADaemonWithTelegram {
    fn broadcasting_to_one_chat() -> Self {
        let config = DaemonConfig {
            telegram: Some(TelegramConfig {
                enabled: true,
                bot_token: "test-token".to_string(),
                chat_ids: vec![BROADCAST_CHAT],
            }),
            ..Default::default()
        };
        let bot_api = Arc::new(InMemoryTelegramSender::new());
        let watcher =
            TelegramSessionWatcher::with_elicitation_select_options_coordinator_and_tracked(
                Arc::new(StdMutex::new(std::collections::HashMap::new())),
                Arc::new(StdMutex::new(ActiveElicitationCoordinator::new())),
                Arc::new(StdMutex::new(TelegramTrackedSessionCoordinator::new())),
            );
        let channel = Arc::new(TelegramDaemonHooks::new(
            config,
            Arc::clone(&bot_api) as Arc<dyn TelegramSender + Send + Sync>,
            Arc::new(tokio::sync::Mutex::new(watcher)),
        ));
        Self { channel, bot_api }
    }

    async fn publish(&self, notification: SessionNotification) {
        // The channel as the bus's subscriber would offer it: wanted, then delivered.
        if self.channel.wants_notification(&notification) {
            let _ = self.channel.on_notification(&notification).await;
        }
    }

    fn html_sent(&self) -> Vec<RecordedHtmlMessage> {
        self.bot_api.recorded_html()
    }

    fn plain_text_sent(&self) -> Vec<(i64, String)> {
        self.bot_api.recorded()
    }
}

/// Drive the paused clock past the pending-question alert grace period, so every alert still
/// held is delivered before a test reads what was sent.
async fn past_the_alert_grace_period() {
    // Let the held-alert task start and register its grace-period timer before the clock
    // moves, then let the woken delivery task run to its send before the outbox is read.
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    tokio::time::advance(std::time::Duration::from_secs(60)).await;
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

/// The message the chat is expected to receive: loud, because the session is blocked on its
/// operator.
fn an_alert_reading(html: &str) -> RecordedHtmlMessage {
    RecordedHtmlMessage {
        chat_id: BROADCAST_CHAT,
        html: html.to_string(),
        silent: false,
    }
}

// ---------------------------------------------------------------------------
// Acceptance
// ---------------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn a_permission_alert_names_the_tool_and_its_input_summary_once_per_request() {
    // Given a daemon with Telegram as its operator channel
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();

    // When a permission to run a command is published, re-published unchanged as the bus does to
    // keep an indicator alive, and then another request follows
    daemon
        .publish(
            a_permission_request()
                .with_id_and_command("request-1", "cargo build && cargo test")
                .build(),
        )
        .await;
    daemon
        .publish(
            a_permission_request()
                .with_id_and_command("request-1", "cargo build && cargo test")
                .build(),
        )
        .await;
    daemon
        .publish(
            a_permission_request()
                .with_id_and_command("request-2", "cargo publish")
                .build(),
        )
        .await;
    past_the_alert_grace_period().await;

    // Then the chat receives one alert per request, each naming the session, the tool and the
    // input summary — escaped, since it is the session's own text inside Telegram's HTML
    assert_eq!(
        daemon.html_sent(),
        vec![
            an_alert_reading(&format!(
                "<i>Session {LABEL} wants to run</i> <code>Bash</code>: <code>cargo build &amp;&amp; cargo test</code>"
            )),
            an_alert_reading(&format!(
                "<i>Session {LABEL} wants to run</i> <code>Bash</code>: <code>cargo publish</code>"
            )),
        ]
    );
    // And none of it was sent as plain text
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}

/// A permission an auto-review (or allow-list, or a person at the terminal) settles within
/// seconds never reaches a chat: by the time the alert's grace period ends, the tool it asked
/// about is already running, so nothing is waiting on a person.
#[tokio::test(start_paused = true)]
async fn a_permission_settled_before_the_grace_period_sends_no_alert() {
    // Given a daemon with Telegram as its operator channel
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();

    // When a permission is published and its tool is running well within the grace period
    daemon.publish(a_permission_request().build()).await;
    daemon
        .publish(a_permission_request().resolved_by_its_tool_running())
        .await;
    past_the_alert_grace_period().await;

    // Then the chat is told nothing: the prompt was never waiting on a person
    assert_eq!(daemon.html_sent(), Vec::<RecordedHtmlMessage>::new());
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}

/// A permission nobody settles is still waiting when the grace period ends, so the chat is told
/// exactly once, as before — the grace period delays the alert, it does not swallow it.
#[tokio::test(start_paused = true)]
async fn a_permission_still_pending_after_the_grace_period_sends_one_alert() {
    // Given a daemon with Telegram as its operator channel
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();

    // When a permission is published and nothing settles it before the grace period ends
    daemon.publish(a_permission_request().build()).await;
    past_the_alert_grace_period().await;

    // Then the chat receives exactly the one alert for that request
    assert_eq!(
        daemon.html_sent(),
        vec![an_alert_reading(&format!(
            "<i>Session {LABEL} wants to run</i> <code>Bash</code>: <code>cargo publish</code>"
        ))]
    );
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}

#[tokio::test(start_paused = true)]
async fn a_question_alert_lists_the_question_and_its_options() {
    // Given a daemon with Telegram as its operator channel
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();

    // When a session asks which language to use, offering two options
    daemon
        .publish(a_question_about_the_language().build())
        .await;
    past_the_alert_grace_period().await;

    // Then the chat receives the question under its header, and each option with its description
    assert_eq!(
        daemon.html_sent(),
        vec![an_alert_reading(&format!(
            "<i>Session {LABEL} asks</i>\n\n<b>Language</b>\nWhich language should the service use?\n\n• Rust: Memory safe, fast\n• Go: Simple to deploy"
        ))]
    );
    // And none of it was sent as plain text
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}

#[tokio::test(start_paused = true)]
async fn no_needs_your_input_alert_follows_while_the_same_prompt_is_pending() {
    // Given a daemon with Telegram as its operator channel, which has told its chat about a permission request
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();
    daemon.publish(a_permission_request().build()).await;

    // When the Notification hook of the same prompt raises the generic status notification
    daemon
        .publish(a_permission_request().followed_by_its_needs_input_status())
        .await;
    past_the_alert_grace_period().await;

    // Then the chat has the one alert, and was not told a second time that the session needs input
    assert_eq!(
        daemon.html_sent(),
        vec![an_alert_reading(&format!(
            "<i>Session {LABEL} wants to run</i> <code>Bash</code>: <code>cargo publish</code>"
        ))]
    );
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}

/// A question set of 20 questions, each with ten options described at length: well over the 4,096
/// bytes one Telegram message may carry.
fn a_question_set_over_the_telegram_limit() -> QuestionNotificationBuilder {
    let questions = (1..=20)
        .map(|n| QuestionNoticeItem {
            header: format!("Choice {n}"),
            question: format!("Which option should step {n} take?"),
            options: (1..=10)
                .map(|o| an_option(&format!("Option {o}"), &"a long description ".repeat(3)))
                .collect(),
            multi_select: false,
        })
        .collect();
    a_permission_request().with_question(QuestionNotice {
        request_id: "request-4".to_string(),
        kind: "select".to_string(),
        tool_name: "AskUserQuestion".to_string(),
        summary: "Which option should step 1 take?".to_string(),
        questions,
    })
}

#[tokio::test(start_paused = true)]
async fn a_question_set_over_the_telegram_limit_is_sent_as_several_well_formed_messages() {
    // Given a daemon with Telegram as its operator channel
    let daemon = ADaemonWithTelegram::broadcasting_to_one_chat();

    // When a session asks a question set too long for one Telegram message
    daemon
        .publish(a_question_set_over_the_telegram_limit().build())
        .await;
    past_the_alert_grace_period().await;

    // Then the chat receives it as several messages, none over the limit, each loud
    let sent = daemon.html_sent();
    assert!(
        sent.len() > 1,
        "expected a split alert, got {} message(s)",
        sent.len()
    );
    for message in &sent {
        assert_eq!(message.chat_id, BROADCAST_CHAT);
        assert!(!message.silent);
        assert!(
            message.html.len() <= 4096,
            "a message of {} bytes passes Telegram's limit",
            message.html.len()
        );
        // And each closes every bold tag it opens, as the Bot API requires
        assert_eq!(
            message.html.matches("<b>").count(),
            message.html.matches("</b>").count(),
            "unbalanced <b> in {:?}",
            message.html
        );
    }
    // And together they carry the whole question set, first question to last
    assert!(sent[0]
        .html
        .starts_with(&format!("<i>Session {LABEL} asks</i>")));
    let last = &sent[sent.len() - 1].html;
    assert!(last.contains("Which option should step 20 take?"), "{last}");
    assert_eq!(daemon.plain_text_sent(), Vec::<(i64, String)>::new());
}
