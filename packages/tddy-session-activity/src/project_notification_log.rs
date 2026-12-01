//! A project's durable log of attention notifications, addressed by cursor (`#home-inbox` 7/8).
//!
//! The notification bus is live-only: right for the drawer, but it loses everything a project-home
//! agent was not connected for. [`ProjectNotificationLog`] is a [`SessionNotificationSubscriber`]
//! that appends every [`SessionNotificationKind::AttentionRequired`] notification of a project's
//! sessions to that project's log on this daemon, where `WaitProjectNotifications` and
//! `ReadProjectNotifications` read it.
//!
//! - **Records.** Each carries a monotonic `seq`, starting at 1 and never reused, and the
//!   notification's own fields (the agent's words, the question's id and content). The project is
//!   resolved from the session's metadata. A session of no project is skipped quietly; one whose
//!   owner or record cannot be resolved is a delivery error the bus logs.
//! - **Window.** The newest [`PROJECT_NOTIFICATION_CAPACITY`] records are kept per project. A cursor
//!   older than the window is reported as `lost`, never silently trimmed.
//! - **Persistence.** Appended as JSON lines to
//!   `<data dir>/projects/<project_id>/notifications.jsonl` and replayed on [`ProjectNotificationLog::open`],
//!   so a cursor survives a daemon restart and `seq` continues where it stopped. The file is rewritten
//!   to the window once it holds twice the window's lines, so it stays bounded.
//! - **Cursor.** The decimal `seq` of the last record a page returned. An empty cursor means "from
//!   now" for a wait and "the newest page" for a read. Paging is `#start-parity` 6/9's
//!   ([`FollowPage`]), with one addition the wait needs: **the `next_cursor` of an empty page is
//!   the log's newest `seq`** (`"0"` for a log that never held a record), not the empty cursor it
//!   was given, so polling from it can neither repeat nor skip a record published in between.
//! - **Scope.** A read or a wait is for one project and one operating-system user, and excludes one
//!   session — the caller's own ([`ProjectNotificationScope`]).
//!
//! Feature doc: docs/ft/daemon/session-notifications.md, docs/ft/daemon/project-concept.md.

mod evicted_messages;
mod paging;
mod relayed;
mod storage;

pub use relayed::{HeldRecord, RelayedAppend, RelayedBatch};

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Notify;
use tokio::time::Instant;

use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_core::WorkflowError;
use tddy_daemon_kernel::session_notification::{
    AgentNotification, QuestionNotice, SessionEndNotice, SessionMessage, SessionNotificationKind,
    SessionNotificationSource,
};
use tddy_tool_engine::project_home_inbox_tools::MAX_WAIT_MS;
use tddy_tool_engine::session_follow::{page_size, parse_cursor, FollowPage};

use crate::session_notifications::{SessionNotification, SessionNotificationSubscriber};

use crate::project_notification_log::paging::lost_after;
use crate::project_notification_log::paging::page_of;
pub use storage::{record_from_json, record_json, record_json_on};

/// How many records a project's log keeps; older ones are evicted and counted.
pub const PROJECT_NOTIFICATION_CAPACITY: usize = 1_000;

/// The longest [`ProjectNotificationLog::wait`] is held, whatever it is asked for: the tools' cap
/// ([`MAX_WAIT_MS`]), the remote-call clamp that keeps one call under every transport's deadline.
pub const MAX_NOTIFICATION_WAIT: Duration = Duration::from_millis(MAX_WAIT_MS);

/// `wait`'s timeout as the log honours it: `requested`, capped at [`MAX_NOTIFICATION_WAIT`].
#[must_use]
pub fn clamp_wait(requested: Duration) -> Duration {
    requested.min(MAX_NOTIFICATION_WAIT)
}

/// Resolves an OS user to the sessions directory its sessions live in, to read a notifying
/// session's project from its metadata. `None` for a user that does not resolve.
pub type SessionsBaseFor = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// One attention notification, as the log keeps and returns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNotificationRecord {
    /// Position in the project's log: 1 for the first record ever, then increasing by one.
    pub seq: u64,
    pub session_id: String,
    /// The session's display label.
    pub label: String,
    pub kind: SessionNotificationKind,
    pub source: SessionNotificationSource,
    /// The operator-facing line.
    pub text: String,
    /// What the agent wrote, for an agent notification (`#home-inbox` 1/8).
    pub agent: Option<AgentNotification>,
    /// What the session asks, with the `request_id` it is answered by (`#home-inbox` 3/8).
    pub question: Option<QuestionNotice>,
    /// How the session's agent ended, for a session-ended record (`#activity-wake` 1/3).
    pub ended: Option<SessionEndNotice>,
    /// The status an activity-status record was raised for (`#activity-wake` 2/3); `None` for
    /// every other source, and for a record written before records carried it.
    pub activity_status: Option<String>,
    /// What one session sent another, for a `message` record (`#activity-wake` 5/5); `None` for
    /// every other source.
    pub message: Option<SessionMessage>,
    /// The tool call that ended, for an `AgentToolCall` record published while a watch asks for
    /// `activity` on its session; `None` for every other source, and for a record written before
    /// records carried it.
    pub activity: Option<tddy_core::agent_activity::ActivityItemNotice>,
    pub at_unix_ms: u64,
    /// The orchestrator that started the session — the `orchestrator_session_id` its changeset
    /// names when the record is appended — or `None` for a session no orchestrator started
    /// (`#orchestrators` 4/11). What a scope's [`ProjectNotificationScope::started_by`] matches.
    pub orchestrator_session_id: Option<String>,
    /// The host the session runs on, for a record another host relayed here (n5, cross-host
    /// watches); `None` for one of this host's own sessions.
    pub daemon_instance_id: Option<String>,
    /// The record's `seq` on [`Self::daemon_instance_id`], for a relayed record.
    pub origin_seq: Option<u64>,
    /// Non-zero only on a **relay gap**: how many of [`Self::daemon_instance_id`]'s records were
    /// evicted there before they could be relayed here. A gap is never an event: the watches count
    /// it as lost, and no reader lists it.
    pub relay_lost: u64,
}

/// Whose records a read or a wait may see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectNotificationScope {
    pub project_id: String,
    /// The operating-system user the sessions belong to.
    pub os_user: String,
    /// The caller's own session, whose notifications are never returned.
    pub exclude_session_id: String,
    /// Only the records whose [`ProjectNotificationRecord::orchestrator_session_id`] is this
    /// session: the caller's own children, for `started_by_me` (`#orchestrators` 4/11). `None` for
    /// every session's records.
    pub started_by: Option<String>,
}

/// A read's answer: a page, and how many records the cursor lost to eviction.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationRead {
    pub page: FollowPage<ProjectNotificationRecord>,
    /// Records of the project after the cursor that were evicted before they were read; `0` when
    /// the cursor is within the window. Counted over the project, whoever's records they were.
    pub lost: u64,
}

/// A wait's answer: a page, how many records the cursor lost to eviction, and whether the wait
/// ended by timing out.
#[derive(Debug, Clone, PartialEq)]
pub struct NotificationWait {
    pub page: FollowPage<ProjectNotificationRecord>,
    /// As [`NotificationRead::lost`]: a cursor evicted while the caller was not reading is reported,
    /// not silently trimmed.
    pub lost: u64,
    /// The wait returned because its timeout passed with nothing new; the page is then empty and
    /// its `next_cursor` is the cursor to wait from again.
    pub timed_out: bool,
}

/// The project notification log of one daemon: a bus subscriber and the reader of what it kept.
pub struct ProjectNotificationLog {
    fs: std::sync::Arc<dyn tddy_fs::Fs>,
    data_dir: PathBuf,
    sessions_base_for: SessionsBaseFor,
    projects: Mutex<HashMap<String, Arc<Project>>>,
    /// Woken whenever a record is appended to any project: what the notification relay waits on.
    appended: Arc<Notify>,
    /// Told of every record of this host's own sessions as it is appended, before any later record
    /// can evict it: how the notification relay routes each one while it is still known (n5).
    on_append: std::sync::OnceLock<AppendHook>,
}

/// What [`ProjectNotificationLog::on_append`] is told: the project, and the record with its OS user.
pub type AppendHook = Arc<dyn Fn(&str, &relayed::HeldRecord) + Send + Sync>;

/// A record as the log holds it: the record, and the OS user whose session made it.
#[derive(Debug, Clone)]
struct Held {
    os_user: String,
    record: ProjectNotificationRecord,
}

impl Held {
    fn visible_to(&self, scope: &ProjectNotificationScope) -> bool {
        // A message, a trunk commit or a queue move is one session's own, read through its watches — never an
        // operator notification (`#activity-wake` 5/5, `#orchestra` 5/9). A tool call's end is its
        // session's own the same way: a watch reads it here, an operator notification never lists it.
        self.os_user == scope.os_user
            && self.record.relay_lost == 0
            && !self.record.source.is_a_sessions_own()
            && self.record.source != SessionNotificationSource::AgentToolCall
            && self.record.session_id != scope.exclude_session_id
            && scope.started_by.as_ref().is_none_or(|orchestrator| {
                self.record.orchestrator_session_id.as_ref() == Some(orchestrator)
            })
    }
}

/// One project's records, and the wake-up its waiters sleep on.
#[derive(Default)]
struct Project {
    state: Mutex<ProjectState>,
    /// Woken whenever a record is appended to the project.
    arrived: Notify,
}

#[derive(Default)]
struct ProjectState {
    /// The newest [`PROJECT_NOTIFICATION_CAPACITY`] records, oldest first.
    window: VecDeque<Held>,
    /// The `seq` of the newest record ever appended; `0` for a log that never held one.
    newest_seq: u64,
    /// The lines the project's file holds, which is rewritten once it has grown past twice the
    /// window.
    lines_on_disk: usize,
    /// The messages the window has evicted: what a reader's `lost` counts.
    evicted_messages: evicted_messages::EvictedMessages,
    /// Per host that relayed records here, the highest of its `seq`s this project holds: a batch
    /// relayed again after a lost acknowledgement appends nothing twice (n5).
    received_through: HashMap<String, u64>,
}

impl Project {
    fn restored(records: Vec<Held>, lines_on_disk: usize) -> Self {
        let newest_seq = records
            .iter()
            .map(|held| held.record.seq)
            .max()
            .unwrap_or(0);
        let skip = records.len().saturating_sub(PROJECT_NOTIFICATION_CAPACITY);
        let received_through = relayed::received_through_of(&records);
        let (window, evicted_messages) =
            evicted_messages::EvictedMessages::split_restored(records, skip);
        Self {
            state: Mutex::new(ProjectState {
                window,
                newest_seq,
                lines_on_disk,
                evicted_messages,
                received_through,
            }),
            arrived: Notify::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ProjectState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Where a read or a wait starts: from the newest page, or after a `seq`.
#[derive(Clone, Copy)]
enum Start {
    Newest,
    After(u64),
}

impl ProjectNotificationLog {
    /// A log persisted under `data_dir` (`<data_dir>/projects/<project_id>/notifications.jsonl`),
    /// holding what a previous run of the daemon recorded there. `sessions_base_for` resolves a
    /// notifying session's project.
    ///
    /// An unreadable file is an error: a log is not started over records it could not read.
    pub fn open(data_dir: &Path, sessions_base_for: SessionsBaseFor) -> anyhow::Result<Self> {
        Self::open_on(
            std::sync::Arc::new(tddy_fs::DiskFs),
            data_dir,
            sessions_base_for,
        )
    }

    /// [`ProjectNotificationLog::open`] through the filesystem port.
    pub fn open_on(
        fs: std::sync::Arc<dyn tddy_fs::Fs>,
        data_dir: &Path,
        sessions_base_for: SessionsBaseFor,
    ) -> anyhow::Result<Self> {
        let projects = storage::replay_all(&*fs, data_dir)?
            .into_iter()
            .map(|replayed| {
                (
                    replayed.project_id,
                    Arc::new(Project::restored(replayed.records, replayed.lines)),
                )
            })
            .collect();
        Ok(Self {
            fs,
            data_dir: data_dir.to_path_buf(),
            sessions_base_for,
            projects: Mutex::new(projects),
            appended: Arc::new(Notify::new()),
            on_append: std::sync::OnceLock::new(),
        })
    }

    /// Up to `limit` records of `scope` after `cursor`, oldest first (default and maximum as the
    /// follow tools'), without waiting.
    ///
    /// An empty `cursor` returns the newest page. An error names why nothing was read: a `cursor`
    /// that is not a decimal `seq`.
    pub fn read(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        limit: Option<usize>,
    ) -> Result<NotificationRead, String> {
        let start = match parse_cursor(cursor)? {
            Some(seq) => Start::After(seq),
            None => Start::Newest,
        };
        let project = self.project(&scope.project_id);
        let state = project.lock();
        let (page, lost) = page_of(&state, scope, start, page_size(limit));
        Ok(NotificationRead { page, lost })
    }

    /// The records of `scope` after `cursor`, holding the call until one arrives or `timeout`
    /// (capped by [`clamp_wait`]) passes. An empty `cursor` waits for the next new record.
    pub async fn wait(
        &self,
        scope: &ProjectNotificationScope,
        cursor: &str,
        timeout: Duration,
    ) -> Result<NotificationWait, String> {
        let cursor = parse_cursor(cursor)?;
        let project = self.project(&scope.project_id);
        let after = match cursor {
            Some(seq) => seq,
            // "From now": what is recorded after this call is what the wait is for.
            None => project.lock().newest_seq,
        };
        let size = page_size(None);
        let deadline = Instant::now() + clamp_wait(timeout);
        loop {
            // Registered before the log is read, so a record appended in between wakes this wait.
            // `notify_waiters` already reaches a `Notified` from its creation; `enable` makes the
            // registration explicit rather than leaning on that guarantee.
            let arrived = project.arrived.notified();
            tokio::pin!(arrived);
            arrived.as_mut().enable();
            let answer = {
                let state = project.lock();
                let (page, lost) = page_of(&state, scope, Start::After(after), size);
                (!page.items.is_empty() || Instant::now() >= deadline).then_some((page, lost))
            };
            if let Some((page, lost)) = answer {
                let timed_out = page.items.is_empty();
                return Ok(NotificationWait {
                    page,
                    lost,
                    timed_out,
                });
            }
            // Returns when a record arrives or the deadline passes; the loop then looks again.
            let _ = tokio::time::timeout_at(deadline, arrived).await;
        }
    }

    /// Every record of `project_id` whose session `os_user` owns, after `seq`, oldest first — and
    /// how many of the project's records after `seq` were evicted before this read.
    ///
    /// Not scoped to exclude any session: a session watch reads its own orchestrator's end through
    /// it (`#activity-wake` 2/3), which [`ProjectNotificationScope`] always excludes.
    pub fn records_after(
        &self,
        project_id: &str,
        os_user: &str,
        seq: u64,
    ) -> (Vec<ProjectNotificationRecord>, u64) {
        let project = self.project(project_id);
        let state = project.lock();
        let records = state
            .window
            .iter()
            .filter(|held| held.os_user == os_user && held.record.seq > seq)
            .map(|held| held.record.clone())
            .collect();
        (records, lost_after(&state, seq))
    }

    /// The newest `seq` recorded for `project_id`, `0` for a project with none: where a watch
    /// created now starts, so it sees only what happens after it (`#activity-wake` 2/3).
    pub fn head_seq(&self, project_id: &str) -> u64 {
        self.project(project_id).lock().newest_seq
    }

    /// The project's log, created empty the first time it is named.
    fn project(&self, project_id: &str) -> Arc<Project> {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(projects.entry(project_id.to_string()).or_default())
    }

    /// The project a notification's session belongs to, from its own record, and the orchestrator
    /// its changeset names as having started it (`None` when nobody did); `None` for a session of
    /// no project. A session whose OS user, record or changeset cannot be read is an error — a
    /// missing changeset is not (it names no orchestrator).
    fn project_of(
        &self,
        notification: &SessionNotification,
    ) -> anyhow::Result<Option<(String, Option<String>)>> {
        validate_session_id_segment(&notification.session_id)
            .map_err(|e| anyhow::anyhow!("{}", e.message()))?;
        let sessions_base = (self.sessions_base_for)(&notification.os_user).ok_or_else(|| {
            anyhow::anyhow!("no sessions directory for OS user {}", notification.os_user)
        })?;
        let session_dir = unified_session_dir_path(&sessions_base, &notification.session_id);
        let metadata = tddy_core::read_session_metadata(&session_dir).map_err(|e| {
            anyhow::anyhow!(
                "session {} has no readable record: {e}",
                notification.session_id
            )
        })?;
        if metadata.project_id.is_empty() {
            return Ok(None);
        }
        // No changeset at all: a session nobody started. One that exists but cannot be read is a
        // delivery error — recording it as "no orchestrator" would silently drop it from its
        // orchestrator's `started_by_me` view.
        let orchestrator = match tddy_core::read_changeset(&session_dir) {
            Ok(changeset) => changeset.orchestrator_session_id,
            Err(WorkflowError::ChangesetMissing(_)) => None,
            Err(e) => {
                return Err(anyhow::anyhow!(
                    "session {} has an unreadable changeset, so its orchestrator is unknown: {e}",
                    notification.session_id
                ))
            }
        };
        Ok(Some((metadata.project_id, orchestrator)))
    }
}

/// Append `held` — whose `seq` is the next one — to `state` and to the project's file at `path`,
/// compacting the file once it has grown past twice the window. `state` is the locked project's,
/// held across the append, so the file's lines are in `seq` order and a record is either recorded
/// whole or not at all.
fn append_held(
    fs: &dyn tddy_fs::Fs,
    path: &Path,
    state: &mut ProjectState,
    held: Held,
) -> anyhow::Result<()> {
    storage::append(fs, path, &held)?;
    state.newest_seq = held.record.seq;
    state.lines_on_disk += 1;
    state.keep_in_window(held);
    if state.lines_on_disk > 2 * PROJECT_NOTIFICATION_CAPACITY {
        match storage::rewrite(fs, path, state.window.iter()) {
            Ok(()) => state.lines_on_disk = state.window.len(),
            // The record is recorded; the file keeps growing until a rewrite succeeds.
            Err(e) => log::warn!(
                target: "tddy_session_activity::project_notification_log",
                "could not compact {}: {e:#}",
                path.display()
            ),
        }
    }
    Ok(())
}

impl ProjectNotificationLog {
    /// Wake whoever waits on `project`'s records, and on any record.
    fn announce(&self, project: &Project) {
        project.arrived.notify_waiters();
        self.appended.notify_waiters();
    }
}

#[async_trait]
impl SessionNotificationSubscriber for ProjectNotificationLog {
    fn name(&self) -> &'static str {
        "project-notification-log"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        // A trunk commit, a queue move or a PR change is activity, but kept: its owner's self-watch
        // reads it here. So is a tool call's end while a watch asks for `activity` on its session
        // — the only tool-call notification a log records, and only while something watches.
        notification.kind == SessionNotificationKind::AttentionRequired
            || matches!(
                notification.source,
                SessionNotificationSource::TrunkCommit
                    | SessionNotificationSource::WorkQueue
                    | SessionNotificationSource::GithubPr
            )
            || (notification.source == SessionNotificationSource::AgentToolCall
                && notification.activity.is_some())
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let Some((project_id, orchestrator)) = self.project_of(notification)? else {
            // A session started without a project is a normal session, not a fault: nothing to
            // record, and nothing for the bus to warn about.
            log::debug!(
                target: "tddy_session_activity::project_notification_log",
                "session {} belongs to no project; its notification is not recorded",
                notification.session_id
            );
            return Ok(());
        };
        let path = storage::project_file(&self.data_dir, &project_id)?;
        let project = self.project(&project_id);
        {
            // Held across the append, so the file's lines are in `seq` order and a record is
            // either recorded whole or not at all.
            let mut state = project.lock();
            let held = Held {
                os_user: notification.os_user.clone(),
                record: ProjectNotificationRecord {
                    seq: state.newest_seq + 1,
                    session_id: notification.session_id.clone(),
                    label: notification.label.clone(),
                    kind: notification.kind,
                    source: notification.source,
                    text: notification.text.clone(),
                    agent: notification.agent.clone(),
                    question: notification.question.clone(),
                    ended: notification.ended.clone(),
                    activity_status: notification.activity_status.clone(),
                    message: notification.message.clone(),
                    activity: notification.activity.clone(),
                    at_unix_ms: notification.at_unix_ms,
                    orchestrator_session_id: orchestrator.clone(),
                    daemon_instance_id: None,
                    origin_seq: None,
                    relay_lost: 0,
                },
            };
            let appended = self.on_append.get().map(|hook| {
                (
                    Arc::clone(hook),
                    relayed::HeldRecord {
                        os_user: held.os_user.clone(),
                        record: held.record.clone(),
                    },
                )
            });
            append_held(&*self.fs, &path, &mut state, held)?;
            // Told under the project's lock, so no later record can evict it first.
            if let Some((hook, record)) = appended {
                hook(&project_id, &record);
            }
        }
        self.announce(&project);
        Ok(())
    }
}
