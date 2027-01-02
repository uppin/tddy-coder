//! Following a target session's hook log: how the hooks of an agent that runs on a **target** — a
//! machine with no tddy software on it — reach the daemon.
//!
//! On a target every hook is `tddy_core::remote_hook_command`: a shell one-liner that appends
//! `<event>\t<hook token>\t<payload on one line>\n` to a log in the session's worktree
//! ([`tddy_core::REMOTE_HOOK_LOG`]). The daemon creates that log before the agent starts
//! ([`create_remote_hook_log`]), reads it through the session's remote shell for as long as the
//! agent runs ([`RemoteHookFollower`]), and removes it when the session goes
//! ([`remove_remote_hook_log`]).
//!
//! The follower runs [`follow_command`] through [`RemoteShell::exec_streamed`], counts the bytes
//! it has read, and hands every whole, well-formed line ([`HookLine::parse`]) to a [`HookSink`], in
//! the order the log holds them. When the stream ends — a dropped connection — it opens another
//! from the byte it had reached, so no hook is lost and none is delivered twice.
//!
//! The log is writable by anything running as the session's user on the target: a line is
//! untrusted input. One with the wrong token, an event no hooks adapter installs or a payload that
//! is not JSON is dropped and counted, never delivered. A hook that waits for an answer (a
//! permission request) is answered through the same shell: [`ActivityHookSink::answering_through`].
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-15-remote-shell-remote-hooks.md.

use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::{ExecRequest, FileMode, RemoteShell, RemoteShellError};

pub use crate::hook_feed::HookFeed;
pub use crate::log_follower::offset::FollowOffset;
pub(crate) use crate::log_follower::shell_quote;
use crate::log_follower::{FileFollower, FollowHealth, FollowedFile, LineSink};

/// Whether `event` is one a followed log may carry: installed by a hooks adapter (Claude Code,
/// Muse or Cursor), or the message line a child reports to its orchestrator with
/// ([`tddy_core::REMOTE_MESSAGE_EVENT`]).
fn is_installed_event(event: &str) -> bool {
    event == tddy_core::REMOTE_MESSAGE_EVENT
        || tddy_core::claude_hooks::CLAUDE_INSTALLED_EVENTS.contains(&event)
        || tddy_core::muse_hooks::MUSE_INSTALLED_EVENTS.contains(&event)
        || tddy_core::cursor_hooks::CURSOR_HOOK_EVENTS.contains(&event)
}

/// One hook an agent on a target reported: a line of its hook log, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct HookLine {
    /// The hook event the command was installed for (`SessionStart`, `Stop`, Cursor's `stop`, …).
    pub event: String,
    /// The event's payload as the agent wrote it to the hook's stdin.
    pub payload: serde_json::Value,
    /// The nonce of a hook that **waits for an answer**
    /// (`tddy_core::remote_answering_hook_command`), written as `<event>@<nonce>` in the line's
    /// first field: the hook on the target waits for `<REMOTE_ANSWERS_DIR>/<nonce>`. `None` for a
    /// hook that only reports.
    pub answer_nonce: Option<String>,
}

/// Why a line of a hook log is not a hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookLineError {
    /// Not `<event>\t<token>\t<payload>`: a torn or foreign line.
    Malformed,
    /// The line's token is not the session's.
    WrongToken,
    /// The event is one no hooks adapter installs.
    UnknownEvent(String),
    /// The payload is not JSON.
    BrokenPayload,
}

impl fmt::Display for HookLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed => write!(f, "the line is not an event, a token and a payload"),
            Self::WrongToken => write!(f, "the line's token is not the session's"),
            Self::UnknownEvent(event) => write!(f, "no hooks adapter installs the event {event}"),
            Self::BrokenPayload => write!(f, "the line's payload is not JSON"),
        }
    }
}

impl std::error::Error for HookLineError {}

impl HookLine {
    /// The hook `line` reports — one line of a hook log, without its newline — when it carries
    /// `expected_token`, names an event a hooks adapter installs (Claude Code's, Muse's or
    /// Cursor's) and its payload is JSON. The payload is everything after the second tab, so a tab
    /// inside it is kept. The token is checked before anything else of the line is looked at.
    pub fn parse(line: &str, expected_token: &str) -> Result<HookLine, HookLineError> {
        let mut fields = line.splitn(3, '\t');
        let (Some(event), Some(token), Some(payload)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return Err(HookLineError::Malformed);
        };
        if token != expected_token {
            return Err(HookLineError::WrongToken);
        }
        let (event, nonce) = match event.split_once('@') {
            Some((event, nonce)) => (event, Some(nonce)),
            None => (event, None),
        };
        if !is_installed_event(event) {
            return Err(HookLineError::UnknownEvent(event.to_string()));
        }
        let payload: serde_json::Value =
            serde_json::from_str(payload).map_err(|_| HookLineError::BrokenPayload)?;
        Ok(HookLine {
            event: event.to_string(),
            payload,
            answer_nonce: nonce.map(str::to_string),
        })
    }
}

/// Where a target session's hooks go: the session-hook handling a local hook reaches.
#[async_trait]
pub trait HookSink: Send + Sync {
    /// One hook the session's agent reported. Called once per hook, in the log's order; the next
    /// is not delivered until this one returns.
    async fn deliver(&self, line: HookLine);

    /// Whether the session's hooks are being received: a stall, an unreachable target, the end of
    /// either, or a backlog caught up. A sink that does not care hears nothing.
    async fn relay_health(&self, _health: HookRelayHealth) {}
}

pub use crate::remote_hook_backlog::{BacklogSummary, HookRelayHealth};

pub use crate::remote_hook_delivery::{ActivityHookSink, HookDeliveryError, HookReportDelivery};

/// The followers of this daemon's sessions, by session id: a target session's hook-log follower,
/// with the shell and worktree its log lives on, and any session's agent-transcript follower — so a
/// session's exit, stop or delete can stop both and remove the hook log without re-deriving where
/// either is.
#[derive(Clone, Default)]
pub struct RemoteHookFollowers {
    entries: Arc<std::sync::Mutex<std::collections::HashMap<String, SessionFollowers>>>,
}

#[derive(Default)]
struct SessionFollowers {
    hooks: Option<RemoteHookEntry>,
    transcript: Option<TranscriptFollowerEntry>,
}

struct RemoteHookEntry {
    follower: RemoteHookFollower,
    shell: Arc<dyn RemoteShell>,
    worktree: std::path::PathBuf,
}

struct TranscriptFollowerEntry {
    follower: FileFollower,
    /// A host lease file whose removal ends the follower's `tail`, for a session on this host.
    lease: Option<std::path::PathBuf>,
}

impl RemoteHookFollowers {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn with_session<T>(&self, session_id: &str, f: impl FnOnce(&mut SessionFollowers) -> T) -> T {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        f(entries.entry(session_id.to_string()).or_default())
    }

    /// Register `session_id`'s hook-log follower, replacing any registered before it (a resume, a
    /// re-attach to an agent still running in tmux). The replaced follower is stopped: two readers
    /// of one log would deliver its hooks twice.
    pub fn insert(
        &self,
        session_id: &str,
        follower: RemoteHookFollower,
        shell: Arc<dyn RemoteShell>,
        worktree: std::path::PathBuf,
    ) {
        let replaced = self.with_session(session_id, |session| {
            session.hooks.replace(RemoteHookEntry {
                follower,
                shell,
                worktree,
            })
        });
        if let Some(replaced) = replaced {
            replaced.follower.follower.abort();
        }
    }

    /// Register `session_id`'s agent-transcript follower, replacing — and stopping — any registered
    /// before it. `lease` is the host file that keeps its `tail` alive, for a host session.
    pub fn insert_transcript(
        &self,
        session_id: &str,
        follower: FileFollower,
        lease: Option<std::path::PathBuf>,
    ) {
        let replaced = self.with_session(session_id, |session| {
            session
                .transcript
                .replace(TranscriptFollowerEntry { follower, lease })
        });
        if let Some(replaced) = replaced {
            replaced.follower.abort();
        }
    }

    /// Stop `session_id`'s registered hook-log follower at once, before its replacement starts: two
    /// readers of one log starting from one persisted offset would deliver its hooks twice.
    pub fn abort_hook_follower(&self, session_id: &str) {
        if let Some(hooks) = self.with_session(session_id, |session| session.hooks.take()) {
            hooks.follower.follower.abort();
        }
    }

    /// Stop `session_id`'s registered transcript follower at once, before its replacement starts.
    pub fn abort_transcript_follower(&self, session_id: &str) {
        if let Some(transcript) = self.with_session(session_id, |session| session.transcript.take())
        {
            transcript.follower.abort();
        }
    }

    /// Append `message` to the messages file of `session_id`'s worktree, through the
    /// shell its hook log is followed through (#host-launch 4/5). A session with no
    /// registered hook follower has no target inbox here and is refused, naming it.
    pub async fn deliver_message_to(
        &self,
        session_id: &str,
        message: &crate::target_messages::OutboundTargetMessage,
    ) -> Result<(), String> {
        let Some((shell, worktree)) = self.inbox_of(session_id) else {
            return Err(format!(
                "session {session_id} has no followed target inbox: no hook follower is \
                 registered for it"
            ));
        };
        crate::target_messages::append_message_to_target(shell.as_ref(), &worktree, message).await
    }

    /// The shell and worktree a message for `session_id` is delivered through: the ones
    /// its registered hook follower reads. `None` for a session with no hook follower —
    /// a transcript-only session has no target inbox.
    fn inbox_of(&self, session_id: &str) -> Option<(Arc<dyn RemoteShell>, std::path::PathBuf)> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        entries.get(session_id).and_then(|session| {
            session
                .hooks
                .as_ref()
                .map(|hooks| (Arc::clone(&hooks.shell), hooks.worktree.clone()))
        })
    }

    /// Whether `session_id` has a hook follower registered: a message for it has a target
    /// inbox to land in. A transcript-only session does not.
    pub fn has_hook_follower(&self, session_id: &str) -> bool {
        self.inbox_of(session_id).is_some()
    }

    /// What `session_id`'s registered hook follower reads, for a reader that measures the log
    /// against the follower: the shell and worktree the log lives on, the log's path, and the
    /// offset the follower has delivered. `None` for a session with no hook follower.
    pub fn hook_feed_of(&self, session_id: &str) -> Option<HookFeed> {
        let entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let hooks = entries.get(session_id)?.hooks.as_ref()?;
        Some(HookFeed::new(
            Arc::clone(&hooks.shell),
            hooks.worktree.clone(),
            hooks.follower.offset.clone(),
        ))
    }

    /// Whether `session_id` has a follower registered: its hook log's or its transcript's.
    pub fn follows(&self, session_id: &str) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(session_id)
            .is_some_and(|session| session.hooks.is_some() || session.transcript.is_some())
    }

    /// Stop `session_id`'s followers and remove its hook log on its target. A session with no
    /// follower registered has nothing to stop. The transcript's offset is kept: the agent's own
    /// file outlives the session, and a resume appends to it.
    pub async fn stop_and_remove_log(&self, fs: &dyn tddy_fs_contract::Fs, session_id: &str) {
        let entry = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(session_id);
        let Some(entry) = entry else {
            return;
        };
        if let Some(transcript) = entry.transcript {
            transcript.follower.stop().await;
            if let Some(lease) = transcript.lease {
                crate::log_follower::offset::remove_if_present_on(fs, &lease, "a transcript lease");
            }
        }
        if let Some(hooks) = entry.hooks {
            let offset = hooks.follower.offset.clone();
            hooks.follower.stop().await;
            // Forgotten only with the log: a log that could not be removed is kept by the next
            // start, and is read on from where this follower stopped, not replayed from its start.
            match remove_remote_hook_log(hooks.shell.as_ref(), &hooks.worktree).await {
                Ok(()) => offset.forget(),
                Err(error) => {
                    log::warn!("removing session {session_id}'s hook log on its target: {error}");
                }
            }
        }
    }
}

/// The command a follower runs on the target to read `log_path` from the byte `offset` on, and
/// everything appended after it, ending once the log is removed: [`crate::log_follower::tail_command`]
/// with the log as its own watch.
#[must_use]
pub fn follow_command(log_path: &str, offset: u64) -> String {
    crate::log_follower::tail_command(log_path, offset, log_path, false)
}

/// What the hook-log creation prints when the log is already there.
const LOG_PRESENT: &str = "tddy-hook-log-present";

/// Create the session's hook log in `worktree` on `shell`'s target — empty, readable and writable
/// by its owner alone — and keep it out of the checkout's git status (`info/exclude`, as the
/// session pointer is). A log already there — a resumed session's — is kept as it is. Returns the
/// log's path on the target: what
/// `tddy_core::HookCommandParams::remote_log` carries and [`RemoteHookFollower::start`] follows.
pub async fn create_remote_hook_log(
    shell: &dyn RemoteShell,
    worktree: &Path,
) -> Result<String, RemoteShellError> {
    let log = tddy_core::remote_hook_log_in(worktree);
    let exclude_command = format!(
        "if exclude=$(git -C {worktree} rev-parse --path-format=absolute --git-path info/exclude 2>/dev/null); then \
         mkdir -p \"$(dirname \"$exclude\")\"; \
         for entry in '/.tddy/hooks.log' '/.tddy/answers/'; do \
         grep -qxF \"$entry\" \"$exclude\" 2>/dev/null || echo \"$entry\" >> \"$exclude\"; done; fi; \
         if [ -e {log} ]; then echo {LOG_PRESENT}; fi",
        worktree = shell_quote(&worktree.to_string_lossy()),
        log = shell_quote(&log),
    );
    let output = shell
        .exec(ExecRequest::new(exclude_command))
        .await?
        .success_or_exited()?;
    // A resume finds the log its session left: it is kept, so a hook the follower has not read yet
    // is still read, and the persisted offset still counts the same file's bytes. Asked in the same
    // round trip — on Coder each costs seconds — and a failed one fails the start rather than being
    // read as "no log".
    if !String::from_utf8_lossy(&output.stdout).contains(LOG_PRESENT) {
        shell.write_file(&log, b"", FileMode::OwnerOnly).await?;
    }
    Ok(log)
}

/// Remove the session's hook log from `worktree` on `shell`'s target. A log that is already gone
/// is not an error.
pub async fn remove_remote_hook_log(
    shell: &dyn RemoteShell,
    worktree: &Path,
) -> Result<(), RemoteShellError> {
    let log = tddy_core::remote_hook_log_in(worktree);
    let answers = worktree
        .join(tddy_core::REMOTE_ANSWERS_DIR)
        .to_string_lossy()
        .into_owned();
    shell
        .exec(ExecRequest::new(format!(
            "rm -f {}; rm -rf {}",
            shell_quote(&log),
            shell_quote(&answers)
        )))
        .await?
        .success_or_exited()?;
    Ok(())
}

/// The reader of one target session's hook log, running until it is stopped.
pub struct RemoteHookFollower {
    follower: FileFollower,
    dropped: Arc<AtomicU64>,
    offset: FollowOffset,
}

impl RemoteHookFollower {
    /// Start following `log_path` on `shell`'s target from its first byte, delivering every line
    /// that carries `hook_token` to `sink`, those written before the follower's first look at the
    /// log too. Must be called inside a tokio runtime.
    ///
    /// A stream that ends, or cannot be opened, is opened again after a back-off, from the byte
    /// the follower had delivered.
    pub fn start(
        shell: Arc<dyn RemoteShell>,
        log_path: &str,
        hook_token: &str,
        sink: Arc<dyn HookSink>,
    ) -> Self {
        Self::start_reading(
            shell,
            log_path,
            hook_token,
            sink,
            FollowOffset::in_memory(),
            BacklogReading::EveryHook,
        )
    }

    /// [`Self::start`], from the byte `offset` holds and keeping it current: a follower started
    /// with the same persisted offset — a resume, a re-wire, a restarted daemon — reads on from the
    /// last line delivered, never from the log's end. What the log already holds past that byte is
    /// caught up, not replayed ([`crate::remote_hook_backlog`]).
    pub fn start_resuming(
        shell: Arc<dyn RemoteShell>,
        log_path: &str,
        hook_token: &str,
        sink: Arc<dyn HookSink>,
        offset: FollowOffset,
    ) -> Self {
        Self::start_reading(
            shell,
            log_path,
            hook_token,
            sink,
            offset,
            BacklogReading::CaughtUp,
        )
    }

    fn start_reading(
        shell: Arc<dyn RemoteShell>,
        log_path: &str,
        hook_token: &str,
        sink: Arc<dyn HookSink>,
        offset: FollowOffset,
        backlog_reading: BacklogReading,
    ) -> Self {
        let dropped = Arc::new(AtomicU64::new(0));
        let lines = Arc::new(HookLines {
            log_path: log_path.to_string(),
            hook_token: hook_token.to_string(),
            sink,
            dropped: Arc::clone(&dropped),
            backlog_reading,
            backlog: tokio::sync::Mutex::default(),
        });
        let follower = FileFollower::start(
            shell,
            FollowedFile {
                path: log_path.to_string(),
                alive_while: log_path.to_string(),
                waits_for_file: false,
                label: "hook log",
            },
            offset.clone(),
            lines,
        );
        Self {
            follower,
            dropped,
            offset,
        }
    }

    /// How many lines this follower has dropped: wrong token, unknown event, broken payload or
    /// torn line.
    pub fn dropped_lines(&self) -> u64 {
        self.dropped.load(Ordering::SeqCst)
    }

    /// Stop following: the remote command is ended and nothing more is delivered. Returns once the
    /// reader is gone.
    pub async fn stop(self) {
        self.follower.stop().await;
    }
}

/// What a follower makes of the hooks already in its log when it starts, or receives again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BacklogReading {
    /// Each one is delivered as it was logged: the reader wants every hook of its session.
    EveryHook,
    /// They are caught up, not replayed, as [`crate::remote_hook_backlog`] says.
    CaughtUp,
}

/// A followed hook log's lines, checked and delivered as hooks.
struct HookLines {
    log_path: String,
    hook_token: String,
    sink: Arc<dyn HookSink>,
    dropped: Arc<AtomicU64>,
    backlog_reading: BacklogReading,
    /// The backlog being caught up, when the follower told one.
    backlog: tokio::sync::Mutex<Option<crate::remote_hook_backlog::Backlog>>,
}

#[async_trait]
impl LineSink for HookLines {
    /// A line that is not a hook is counted and logged with why — never with its content, which is
    /// untrusted. A line of a backlog is caught up as [`crate::remote_hook_backlog`] says.
    async fn line(&self, line: &[u8], end_offset: u64) {
        let text = String::from_utf8_lossy(line);
        let parsed = HookLine::parse(&text, &self.hook_token);
        if let Err(error) = &parsed {
            self.dropped.fetch_add(1, Ordering::SeqCst);
            log::warn!(
                "remote hook log {}: a line was dropped: {error}",
                self.log_path
            );
        }
        let mut backlog = self.backlog.lock().await;
        let Some(caught_up) = backlog.as_mut() else {
            if let Ok(hook) = parsed {
                self.sink.deliver(hook).await;
            }
            return;
        };
        let step = caught_up.line(parsed.ok(), end_offset);
        let finished = step.summary.is_some();
        for hook in step.deliver {
            self.sink.deliver(hook).await;
        }
        if let Some(summary) = step.summary {
            log::info!(
                "remote hook log {}: caught up its backlog: {summary:?}",
                self.log_path
            );
            self.sink
                .relay_health(HookRelayHealth::CaughtUp(summary))
                .await;
        }
        if finished {
            *backlog = None;
        }
    }

    async fn health(&self, health: FollowHealth) {
        let relay = match health {
            FollowHealth::Backlog { .. } if self.backlog_reading == BacklogReading::EveryHook => {
                return;
            }
            FollowHealth::Backlog { from, ends_at } => {
                let mut backlog = self.backlog.lock().await;
                match backlog.as_mut() {
                    Some(caught_up) => caught_up.extend_to(ends_at),
                    None => {
                        *backlog = Some(crate::remote_hook_backlog::Backlog::new(
                            &self.log_path,
                            from,
                            ends_at,
                        ))
                    }
                }
                return;
            }
            FollowHealth::Stalled {
                at_byte,
                file_size,
                reason,
            } => HookRelayHealth::Stalled {
                log: self.log_path.clone(),
                at_byte,
                log_size: file_size,
                reason,
            },
            FollowHealth::Unreachable { at_byte, reason } => HookRelayHealth::Unreachable {
                log: self.log_path.clone(),
                at_byte,
                reason,
            },
            FollowHealth::Resumed { at_byte } => HookRelayHealth::Resumed {
                log: self.log_path.clone(),
                at_byte,
            },
        };
        self.sink.relay_health(relay).await;
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    const TOKEN: &str = "tok-7f3a9c";

    #[test]
    fn a_line_with_the_sessions_token_is_its_event_and_its_payload() {
        // Given
        let line = format!(r#"Stop	{TOKEN}	{{"hook_event_name":"Stop","session_id":"c-41"}}"#);

        // When
        let hook = HookLine::parse(&line, TOKEN);

        // Then
        assert_eq!(
            hook,
            Ok(HookLine {
                event: "Stop".to_string(),
                payload: serde_json::json!({"hook_event_name": "Stop", "session_id": "c-41"}),
                answer_nonce: None,
            })
        );
    }

    #[test]
    fn a_waiting_hooks_line_carries_its_nonce() {
        // Given the line a waiting permission hook appended
        let line = format!(
            "PermissionRequest@4711\t{TOKEN}\t{}",
            r#"{"hook_event_name":"PermissionRequest","tool_name":"Read"}"#
        );

        // When
        let hook = HookLine::parse(&line, TOKEN);

        // Then the event is the event, and the nonce is what the hook waits for
        assert_eq!(
            hook,
            Ok(HookLine {
                event: "PermissionRequest".to_string(),
                payload: serde_json::json!({"hook_event_name": "PermissionRequest", "tool_name": "Read"}),
                answer_nonce: Some("4711".to_string()),
            })
        );
    }

    #[test]
    fn a_cursor_event_is_a_hook_too() {
        // Given a line logged by Cursor, whose events are camel-cased
        let line =
            format!(r#"beforeSubmitPrompt	{TOKEN}	{{"hook_event_name":"beforeSubmitPrompt"}}"#);

        // When
        let event = HookLine::parse(&line, TOKEN).map(|hook| hook.event);

        // Then
        assert_eq!(event, Ok("beforeSubmitPrompt".to_string()));
    }

    #[test]
    fn a_tab_inside_the_payload_stays_in_the_payload() {
        // Given a payload holding a raw tab between two of its members
        let line = format!("PostToolUse\t{TOKEN}\t{{\"tool_name\":\"Bash\",\t\"cwd\":\"/srv\"}}");

        // When
        let payload = HookLine::parse(&line, TOKEN).map(|hook| hook.payload);

        // Then
        assert_eq!(
            payload,
            Ok(serde_json::json!({"tool_name": "Bash", "cwd": "/srv"}))
        );
    }

    #[test]
    fn a_line_with_another_token_is_refused() {
        // Given a well-formed line written with a token that is not the session's
        let line = r#"Stop	tok-of-another-session	{"hook_event_name":"Stop"}"#;

        // When
        let hook = HookLine::parse(line, TOKEN);

        // Then
        assert_eq!(hook, Err(HookLineError::WrongToken));
    }

    #[test]
    fn the_token_is_checked_before_the_event() {
        // Given a line wrong in both its token and its event
        let line = r#"Reboot	tok-of-another-session	{"hook_event_name":"Reboot"}"#;

        // When
        let hook = HookLine::parse(line, TOKEN);

        // Then
        assert_eq!(hook, Err(HookLineError::WrongToken));
    }

    #[test]
    fn an_event_no_adapter_installs_is_refused_by_name() {
        // Given
        let line = format!(r#"Reboot	{TOKEN}	{{"hook_event_name":"Reboot"}}"#);

        // When
        let hook = HookLine::parse(&line, TOKEN);

        // Then
        assert_eq!(hook, Err(HookLineError::UnknownEvent("Reboot".to_string())));
    }

    #[test]
    fn a_payload_that_is_not_json_is_refused() {
        // Given a line torn in the middle of its payload
        let line = format!(r#"Stop	{TOKEN}	{{"hook_event_name":"St"#);

        // When
        let hook = HookLine::parse(&line, TOKEN);

        // Then
        assert_eq!(hook, Err(HookLineError::BrokenPayload));
    }

    #[test]
    fn a_line_without_a_payload_field_is_malformed() {
        // Given a line holding an event and the session's token and nothing after them
        let line = format!("Stop\t{TOKEN}");

        // When
        let hook = HookLine::parse(&line, TOKEN);

        // Then
        assert_eq!(hook, Err(HookLineError::Malformed));
    }

    #[test]
    fn the_follow_command_starts_at_the_first_byte_of_a_log_not_read_yet() {
        // Given
        let log = "/home/dev/repo/.worktrees/s1/.tddy/hooks.log";

        // When
        let command = follow_command(log, 0);

        // Then
        assert_eq!(
            command,
            "stty -opost 2>/dev/null; \
             tail -c +1 -f '/home/dev/repo/.worktrees/s1/.tddy/hooks.log' 2>/dev/null & t=$!; \
             (while [ -e '/home/dev/repo/.worktrees/s1/.tddy/hooks.log' ]; do sleep 1; done; \
             kill \"$t\") >/dev/null 2>&1 & wait \"$t\""
        );
    }

    #[test]
    fn the_follow_command_resumes_one_byte_past_what_was_read() {
        // Given a log of which 4096 bytes were read
        let log = "/home/dev/repo/.worktrees/s1/.tddy/hooks.log";

        // When
        let command = follow_command(log, 4096);

        // Then
        assert_eq!(
            command,
            "stty -opost 2>/dev/null; \
             tail -c +4097 -f '/home/dev/repo/.worktrees/s1/.tddy/hooks.log' 2>/dev/null & t=$!; \
             (while [ -e '/home/dev/repo/.worktrees/s1/.tddy/hooks.log' ]; do sleep 1; done; \
             kill \"$t\") >/dev/null 2>&1 & wait \"$t\""
        );
    }

    #[test]
    fn the_follow_command_quotes_a_log_path_with_a_space_and_a_quote() {
        // Given
        let log = "/home/dev/o'brien's repo/.tddy/hooks.log";

        // When
        let command = follow_command(log, 0);

        // Then
        assert_eq!(
            command,
            r#"stty -opost 2>/dev/null; tail -c +1 -f '/home/dev/o'\''brien'\''s repo/.tddy/hooks.log' 2>/dev/null & t=$!; (while [ -e '/home/dev/o'\''brien'\''s repo/.tddy/hooks.log' ]; do sleep 1; done; kill "$t") >/dev/null 2>&1 & wait "$t""#
        );
    }

    /// The daemon's end, recording what each delivered hook reported.
    #[derive(Default)]
    struct ARecordingDaemon {
        statuses: std::sync::Mutex<Vec<String>>,
        activities: std::sync::Mutex<Vec<(String, String)>>,
    }

    #[async_trait]
    impl HookReportDelivery for ARecordingDaemon {
        async fn report_session_status(
            &self,
            request: tddy_service_interface::proto::activity::ReportSessionStatusRequest,
        ) -> Result<
            tddy_service_interface::proto::activity::ReportSessionStatusResponse,
            HookDeliveryError,
        > {
            self.statuses
                .lock()
                .unwrap()
                .push(format!("{} {}", request.hook_event_name, request.tool_name));
            Ok(Default::default())
        }

        async fn report_agent_activity(
            &self,
            request: tddy_service_interface::proto::activity::ReportAgentActivityRequest,
        ) -> Result<(), HookDeliveryError> {
            self.activities
                .lock()
                .unwrap()
                .push((request.event, request.tool_name));
            Ok(())
        }

        async fn await_question_answer(
            &self,
            _request: tddy_service_interface::proto::activity::AwaitQuestionAnswerRequest,
        ) -> Result<
            tddy_service_interface::proto::activity::AwaitQuestionAnswerResponse,
            HookDeliveryError,
        > {
            Ok(Default::default())
        }
    }

    /// The catch-all `PreToolUse` hook reports the tool call and never a status: the question tools
    /// are reported by the hook that waits for their answer (`#target-parity` 4/7).
    #[tokio::test]
    async fn a_reporting_pre_tool_use_line_reports_the_call_and_no_status() {
        // Given
        let daemon = Arc::new(ARecordingDaemon::default());
        let sink = ActivityHookSink::new(daemon.clone(), "s1", TOKEN, "dev");

        // When the catch-all hook reports a shell command and a question
        for payload in [
            serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_use_id": "toolu_01", "tool_input": {"command": "ls"}}),
            serde_json::json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion", "tool_input": {"questions": []}}),
        ] {
            sink.deliver(HookLine {
                event: "PreToolUse".to_string(),
                payload,
                answer_nonce: None,
            })
            .await;
        }

        // Then the shell command is a running call, the question nothing, and no status was sent
        assert_eq!(
            (
                daemon.statuses.lock().unwrap().clone(),
                daemon.activities.lock().unwrap().clone()
            ),
            (
                Vec::<String>::new(),
                vec![("PreToolUse".to_string(), "Bash".to_string())]
            )
        );
    }
}
