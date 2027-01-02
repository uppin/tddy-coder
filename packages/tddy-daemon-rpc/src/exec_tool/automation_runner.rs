//! The automations engine's delivery ports and its feed (`#automations` 2/4).
//!
//! [`AutomationDelivery`] is what the engine asks when a run comes due: what the target is doing,
//! and how its action is delivered — a turn pasted into the target's terminal, a message published
//! on the host's bus from the automation's creator session. [`AutomationTrigger`] is the bus
//! subscriber that feeds the engine every record the project log appends, and
//! [`ExecToolRpcHandler::start_automation_runner`] runs the engine over them: a one-second tick,
//! and an event release as its cue arrives.
//!
//! The engine, the store and the trigger are separate objects on purpose: the store is installed
//! on the host (composition root), the engine is built over it beside the tools that write it, and
//! the trigger is registered on the bus before either exists.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionMessage, SessionNotificationSource,
};
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_session_activity_api::api::notification_subscriber::SessionNotificationSubscriber;
use tddy_session_activity_api::api::project_notifications::{
    ProjectNotificationRecord, SessionsBaseFor,
};
use tddy_session_activity_api::api::session_labels::SessionLabels;
use tddy_session_activity_api::api::session_watches::WatchKind;
use tddy_session_activity_rules::idle_transitions::ActivityPhase;
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;
use tddy_tool_engine_api::api::typing::TerminalTyping;

use crate::exec_tool::project_home::turn::{
    paste_and_submit_to, terminal_submit_key, until_the_terminal_has_drawn,
};
use tddy_service_interface::proto::session::{ResumeSessionRequest, Signal};

use super::ExecToolRpcHandler;
use crate::work_queue::activity::SessionPublisher;
use tddy_automations_api::api::host_automations::AutomationRuns;
use tddy_automations_api::api::limits::EXCLUDED_EVENT_KINDS;
use tddy_automations_api::api::model::{Automation, ProjectScope};
use tddy_automations_api::api::ports::{AutomationPorts, SessionEvent, TargetState};

/// How often the runner ticks the engine: one second, per the changeset's decision.
const RUN_TICK: Duration = Duration::from_secs(1);

/// How many cues wait for the runner before the trigger waits for it: a backlog larger than this
/// is a runner that stopped keeping up.
const CUE_CAPACITY: usize = 256;

/// The bus subscriber that feeds the engine every record the project log appends (`#automations`
/// 3/4), as its watch kind — except the kinds no event trigger may ask for — for a session this
/// host holds. A session whose record cannot be read here is not fed: it is not one of this host's,
/// and the engine's targets are local.
///
/// The cue's kind is the one a session watch would name for the same record, so the engine matches
/// event triggers on the vocabulary the watch tools already teach.
pub struct AutomationTrigger {
    /// The filesystem port the notification's session record is read through, built by the
    /// wiring that started the daemon.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    cues: tokio::sync::mpsc::Sender<SessionEvent>,
    sessions_base_for: SessionsBaseFor,
}

/// The watch kind of `notification` when an event trigger may ask for it: not one of the
/// high-volume or owner-only kinds, and one a watch names at all.
fn fed_kind(notification: &SessionNotification) -> Option<&'static str> {
    WatchKind::of_notification(notification)
        .map(WatchKind::as_str)
        .filter(|kind| !EXCLUDED_EVENT_KINDS.contains(kind))
}

/// The trigger's end of the cue channel, held until the runner starts.
pub struct AutomationCues(tokio::sync::mpsc::Receiver<SessionEvent>);

impl AutomationTrigger {
    /// A trigger to register on the bus, and the cues it sends, for
    /// [`ExecToolRpcHandler::start_automation_runner`].
    pub fn channel(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        sessions_base_for: SessionsBaseFor,
    ) -> (Self, AutomationCues) {
        let (cues, received) = tokio::sync::mpsc::channel(CUE_CAPACITY);
        (
            Self {
                fs,
                cues,
                sessions_base_for,
            },
            AutomationCues(received),
        )
    }
}

#[async_trait]
impl SessionNotificationSubscriber for AutomationTrigger {
    fn name(&self) -> &'static str {
        "automations"
    }

    fn wants(&self, notification: &SessionNotification) -> bool {
        ProjectNotificationRecord::is_kept_of(notification) && fed_kind(notification).is_some()
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let Some(kind) = fed_kind(notification) else {
            return Ok(());
        };
        let Some(sessions_base) = (self.sessions_base_for)(&notification.os_user) else {
            log::debug!(
                "automations: os user {} does not resolve to a sessions directory, session {}'s {kind} is not fed",
                notification.os_user,
                notification.session_id
            );
            return Ok(());
        };
        let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &sessions_base,
            &notification.session_id,
        );
        let project_id = match tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        ) {
            Ok(metadata) => metadata.project_id,
            Err(e) => {
                log::debug!(
                    "automations: session {}'s record cannot be read, its {kind} is not fed ({e})",
                    notification.session_id
                );
                return Ok(());
            }
        };
        let event = SessionEvent {
            scope: ProjectScope {
                project_id,
                os_user: notification.os_user.clone(),
            },
            session_id: notification.session_id.clone(),
            kind: kind.to_string(),
        };
        // A full channel makes this wait for the runner: an arm or a cancel is not recoverable
        // from the next tick's state, so a cue is never dropped while the runner lives. Only a
        // runner that is gone (the daemon is stopping) refuses it.
        let _ = self.cues.send(event).await;
        Ok(())
    }
}

/// [`AutomationPorts`] over this host: the engine's view of its targets and its delivery.
pub(super) struct AutomationDelivery {
    /// The filesystem port a target session's record is read through, shared with the daemon.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: PathBuf,
    /// Where a user's sessions live, as the host resolves it.
    user_dirs: Arc<dyn UserDirs>,
    terminals: DaemonTerminalSessionStore,
    /// Types a turn into a terminal; `None` on a host given no exec tools, which refuses one.
    typing: Option<Arc<dyn TerminalTyping>>,
    /// The bus a `post_message` is published on; `None` on a host with none.
    bus: Option<SessionPublisher>,
    /// Names a target session the way every other surface does.
    labels: Arc<dyn SessionLabels>,
    /// The host's session start paths, late-bound; a delivery before they are attached is refused.
    session_launch: Arc<OnceLock<LaunchSessions>>,
    /// Who an OS user is on GitHub, for the token a stop or resume acts under.
    config: tddy_daemon_kernel_config::DaemonConfig,
    /// Signs the token a stop or resume acts under, as the work-queue schedules do after a restart;
    /// `None` on a daemon that signs none, which refuses both.
    session_token_signer: Option<tddy_github_session_token::SessionTokenSigner>,
}

impl AutomationDelivery {
    /// The delivery ports over `host`, sharing the session-launch cell `handler` fills when the
    /// families are attached.
    pub(super) fn from_host(
        host: &tddy_session_lifecycle::connection_service::DaemonSessionHost,
        session_launch: Arc<OnceLock<LaunchSessions>>,
    ) -> Self {
        Self {
            fs: host.fs(),
            tddy_data_dir: host.tddy_data_dir().to_path_buf(),
            user_dirs: host.user_dirs(),
            terminals: host.terminal_sessions(),
            typing: host.session_tools().map(|tools| tools.typing),
            bus: host.notification_publisher(),
            labels: host.labels_without_agents(),
            session_launch,
            config: host.config().clone(),
            session_token_signer: host.session_token_signer(),
        }
    }

    /// The host's session start paths, or the refusal of a delivery before they are attached.
    fn launch(&self, what: &str) -> Result<&LaunchSessions, String> {
        self.session_launch.get().ok_or_else(|| {
            format!("this daemon's session host is not attached yet, so no {what} can be delivered")
        })
    }

    /// What types a turn into a terminal, or the refusal on a host given no exec tools.
    fn typing(&self) -> Result<&dyn TerminalTyping, String> {
        self.typing.as_deref().ok_or_else(|| {
            "this host has no exec tools installed, so it cannot type into a session's terminal"
                .to_string()
        })
    }

    /// A short-lived session token of the GitHub user `scope`'s OS user maps to: what a stop or a
    /// resume acts under, since an automation run has no caller. Minted at each use, never kept.
    fn token_of(&self, scope: &ProjectScope) -> Result<String, String> {
        let signer = self.session_token_signer.as_ref().ok_or_else(|| {
            "this daemon signs no session tokens, so an automation cannot act as its user"
                .to_string()
        })?;
        let mapping = self
            .config
            .users
            .mapping_for_os_user(&scope.os_user)
            .ok_or_else(|| {
                format!(
                    "os user {} is mapped to no GitHub user, so an automation cannot act as it",
                    scope.os_user
                )
            })?;
        let login = mapping.github_user;
        Ok(signer.mint_access(&tddy_github_session_token::GitHubUser {
            id: 0,
            avatar_url: String::new(),
            name: login.clone(),
            login,
        }))
    }

    /// The key that submits a turn into `session_id`'s terminal, by the `turn_input` its agent's
    /// spec declares, or the refusal naming why it takes none.
    fn submit_key_of(
        &self,
        launch: &LaunchSessions,
        scope: &ProjectScope,
        session_id: &str,
    ) -> Result<String, String> {
        let sessions_base = self.sessions_base_of(scope)?;
        let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &sessions_base,
            session_id,
        );
        let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        )
        .map_err(|e| format!("cannot read session {session_id}'s record: {e}"))?;
        let session_type = metadata.session_type.as_deref().unwrap_or_default();
        let agent = launch
            .coding_agents
            .agents()
            .for_session_type(session_type)
            .ok_or_else(|| {
                format!(
                    "session {session_id} is of type {session_type:?}, which no coding agent declares, so it takes no message"
                )
            })?;
        let slot = agent.turn_input().cloned().ok_or_else(|| {
            format!(
                "agent {} declares no turn_input, so a session of it takes no message",
                agent.id
            )
        })?;
        terminal_submit_key(session_id, slot)
    }

    /// The sessions directory `scope`'s records live in.
    fn sessions_base_of(&self, scope: &ProjectScope) -> Result<PathBuf, String> {
        self.user_dirs
            .sessions_base_for_user(&scope.os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| {
                format!(
                    "os user {} does not resolve to a sessions directory",
                    scope.os_user
                )
            })
    }
}

#[async_trait]
impl AutomationPorts for AutomationDelivery {
    async fn target_state(&self, scope: &ProjectScope, session_id: &str) -> TargetState {
        let sessions_base = match self.sessions_base_of(scope) {
            Ok(sessions_base) => sessions_base,
            Err(e) => {
                log::warn!("automations: target {session_id} reads as stopped: {e}");
                return TargetState::Stopped;
            }
        };
        let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &sessions_base,
            session_id,
        );
        let metadata = match tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        ) {
            Ok(metadata) => metadata,
            Err(e) => {
                log::debug!(
                    "automations: target {session_id} has no readable record, it reads as stopped ({e})"
                );
                return TargetState::Stopped;
            }
        };
        if !self.terminals.live_sessions().await.contains(session_id) {
            return TargetState::Stopped;
        }
        match tddy_session_activity_rules::idle_transitions::phase_of(
            metadata.activity_status.as_deref(),
        ) {
            ActivityPhase::Active => TargetState::Busy,
            ActivityPhase::Gone => TargetState::Stopped,
            ActivityPhase::Idle => {
                let waits = tddy_changeset_format::pending_question::read_pending_question_on(
                    self.fs.as_ref(),
                    &session_dir,
                )
                .is_ok_and(|pending| pending.is_some());
                if waits {
                    TargetState::Busy
                } else {
                    TargetState::Idle
                }
            }
        }
    }

    async fn send_turn(
        &self,
        automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        let launch = self.launch("turn")?;
        let submit_key = self.submit_key_of(launch, &automation.scope, session_id)?;
        paste_and_submit_to(
            self.typing()?,
            &self.terminals,
            session_id,
            text,
            &submit_key,
        )
        .await
        .map(|_echo_seen| ())
    }

    async fn post_message(
        &self,
        automation: &Automation,
        session_id: &str,
        text: &str,
    ) -> Result<(), String> {
        let bus = self
            .bus
            .as_ref()
            .ok_or_else(|| "this host publishes no session messages".to_string())?;
        let sessions_base = self.sessions_base_of(&automation.scope)?;
        let message_id = format!("m-{}", uuid::Uuid::new_v4());
        bus.publish(SessionNotification {
            session_id: automation.created_by_session_id.clone(),
            os_user: automation.scope.os_user.clone(),
            label: self
                .labels
                .label_for(&sessions_base, &automation.created_by_session_id),
            kind: tddy_daemon_kernel_api::api::session_notification::SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::Message,
            text: text.to_string(),
            agent: None,
            question: None,
            ended: None,
            activity_status: None,
            message: Some(SessionMessage {
                to_session_id: session_id.to_string(),
                message_id,
                reply_to: None,
                text: text.to_string(),
                // An automation's target is a session of this host: nothing to relay.
                to_daemon_instance_id: None,
            }),
            activity: None,
            at_unix_ms: tddy_daemon_kernel_api::api::now_unix_ms(),
            captured: None,
            passphrase: None,
        })
        .await;
        Ok(())
    }

    async fn stop_session(&self, automation: &Automation, session_id: &str) -> Result<(), String> {
        let launch = self.launch("stop")?;
        let sessions_base = self.sessions_base_of(&automation.scope)?;
        let session_dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            &sessions_base,
            session_id,
        );
        // As `TerminateSession` does: a `terminate_session` task, SIGTERM and the grace.
        launch
            .terminate_session_dir(
                &automation.scope.os_user,
                &session_dir,
                session_id,
                Signal::Sigterm as i32,
                &self.token_of(&automation.scope)?,
                tddy_agent_launch::terminate_task::StopCause::Terminate,
            )
            .await
            .map(|_| ())
            .map_err(|status| format!("cannot stop: {}", status.message()))
    }

    async fn resume_session(
        &self,
        automation: &Automation,
        session_id: &str,
        text: Option<&str>,
    ) -> Result<(), String> {
        let launch = self.launch("resume")?;
        // Refused before anything is resumed: a message the agent cannot take must not leave the
        // session resumed with the message dropped.
        let submit_key = text
            .map(|_| self.submit_key_of(launch, &automation.scope, session_id))
            .transpose()?;
        launch
            .resume_session_at_session_coordinate(tddy_rpc::Request::direct(ResumeSessionRequest {
                session_token: self.token_of(&automation.scope)?,
                session_id: session_id.to_string(),
                legacy_connect: false,
            }))
            .await
            .map_err(|status| format!("cannot resume: {}", status.message()))?;
        if let (Some(text), Some(submit_key)) = (text, submit_key) {
            until_the_terminal_has_drawn(&self.terminals, session_id).await?;
            paste_and_submit_to(
                self.typing()?,
                &self.terminals,
                session_id,
                text,
                &submit_key,
            )
            .await
            .map_err(|e| format!("resumed, but the message was not delivered: {e}"))?;
        }
        Ok(())
    }
}

impl ExecToolRpcHandler {
    /// The engine this handler was built with, if its host keeps automations.
    pub(crate) fn automation_engine(&self) -> Option<Arc<dyn AutomationRuns>> {
        self.automation_engine.clone()
    }

    /// Run this host's automations engine over `cues`: a one-second tick, and an event release as
    /// its cue arrives. `None` when the host keeps no automations store — there is nothing to run.
    pub fn start_automation_runner(
        self: &Arc<Self>,
        cues: AutomationCues,
    ) -> Option<tokio::task::JoinHandle<()>> {
        let engine = self.automation_engine()?;
        Some(tokio::spawn(run(engine, cues.0)))
    }
}

/// The runner task: tick, or release a pending run, whichever comes first. The clock is the wall
/// clock — the tests name their own `now`, the daemon runs on this one.
async fn run(engine: Arc<dyn AutomationRuns>, mut cues: tokio::sync::mpsc::Receiver<SessionEvent>) {
    let mut tick = tokio::time::interval(RUN_TICK);
    // A tick missed while a release ran is not caught up: the next tick runs whatever is due.
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = tick.tick() => engine.tick(tddy_daemon_kernel_api::api::now_unix_ms()).await,
            event = cues.recv() => match event {
                Some(event) => {
                    engine
                        .on_session_event(&event, tddy_daemon_kernel_api::api::now_unix_ms())
                        .await
                }
                // The trigger is gone: the bus that held it is gone with the daemon.
                None => return,
            },
        }
    }
}
