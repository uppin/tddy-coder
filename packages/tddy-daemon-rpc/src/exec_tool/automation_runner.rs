//! The automations engine's delivery ports and its feed (`#automations` 2/4).
//!
//! [`AutomationDelivery`] is what the engine asks when a run comes due: what the target is doing,
//! and how its action is delivered — a turn pasted into the target's terminal, a message published
//! on the host's bus from the automation's creator session. [`AutomationTrigger`] is the bus
//! subscriber that feeds the engine every `became_idle` record, and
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
use tddy_daemon_kernel::session_notification::{SessionMessage, SessionNotificationSource};
use tddy_daemon_kernel::user_paths::sessions_base_for_user;
use tddy_session_activity::idle_transitions::ActivityPhase;
use tddy_session_activity::session_notification_publishing::resolve_session_label;
use tddy_session_activity::session_notifications::{
    SessionNotification, SessionNotificationBus, SessionNotificationSubscriber,
};
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;

use crate::exec_tool::project_home::turn::{paste_and_submit_to, terminal_submit_key};

use super::ExecToolRpcHandler;
use tddy_automations::{
    Automation, AutomationEngine, AutomationPorts, ProjectScope, SessionEvent, TargetState,
};

/// How often the runner ticks the engine: one second, per the changeset's decision.
const RUN_TICK: Duration = Duration::from_secs(1);

/// How many `became_idle` cues wait for the runner before one is dropped: a backlog larger than
/// this is a runner that stopped keeping up, not one more event would fix.
const CUE_CAPACITY: usize = 256;

/// The watch kind the trigger feeds the engine: the one a session's turn to idle is recorded as
/// (`#automations` 1/4).
const BECAME_IDLE: &str = "became_idle";

/// The bus subscriber that feeds the engine every `became_idle` record of a session this host
/// holds. A session whose record cannot be read here is not fed: it is not one of this host's, and
/// the engine's targets are local.
pub struct AutomationTrigger {
    cues: tokio::sync::mpsc::Sender<SessionEvent>,
    sessions_base_for: tddy_session_activity::project_notification_log::SessionsBaseFor,
}

/// The trigger's end of the cue channel, held until the runner starts.
pub struct AutomationCues(tokio::sync::mpsc::Receiver<SessionEvent>);

impl AutomationTrigger {
    /// A trigger to register on the bus, and the cues it sends, for
    /// [`ExecToolRpcHandler::start_automation_runner`].
    pub fn channel(
        sessions_base_for: tddy_session_activity::project_notification_log::SessionsBaseFor,
    ) -> (Self, AutomationCues) {
        let (cues, received) = tokio::sync::mpsc::channel(CUE_CAPACITY);
        (
            Self {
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
        notification.source == SessionNotificationSource::BecameIdle
    }

    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()> {
        let Some(sessions_base) = (self.sessions_base_for)(&notification.os_user) else {
            log::debug!(
                "automations: os user {} does not resolve to a sessions directory, session {}'s became_idle is not fed",
                notification.os_user,
                notification.session_id
            );
            return Ok(());
        };
        let session_dir = tddy_core::session_lifecycle::unified_session_dir_path(
            &sessions_base,
            &notification.session_id,
        );
        let project_id = match tddy_core::read_session_metadata(&session_dir) {
            Ok(metadata) => metadata.project_id,
            Err(e) => {
                log::debug!(
                    "automations: session {}'s record cannot be read, its became_idle is not fed ({e})",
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
            kind: BECAME_IDLE.to_string(),
        };
        // A full channel means the runner stopped keeping up; the run it stands for is released by
        // the next tick's state instead, so dropping the cue loses nothing the engine cannot
        // recover.
        let _ = self.cues.send(event).await;
        Ok(())
    }
}

/// [`AutomationPorts`] over this host: the engine's view of its targets and its delivery.
pub(super) struct AutomationDelivery {
    tddy_data_dir: PathBuf,
    terminals: DaemonTerminalSessionStore,
    /// The bus a `post_message` is published on; `None` on a host with none.
    bus: Option<Arc<SessionNotificationBus>>,
    /// The host's session start paths, late-bound; a delivery before they are attached is refused.
    session_launch: Arc<OnceLock<LaunchSessions>>,
}

impl AutomationDelivery {
    /// The delivery ports over `host`, sharing the session-launch cell `handler` fills when the
    /// families are attached.
    pub(super) fn from_host(
        host: &tddy_session_lifecycle::connection_service::DaemonSessionHost,
        session_launch: Arc<OnceLock<LaunchSessions>>,
    ) -> Self {
        Self {
            tddy_data_dir: host.tddy_data_dir().to_path_buf(),
            terminals: host.terminal_sessions(),
            bus: host.session_notification_bus(),
            session_launch,
        }
    }

    /// The sessions directory `scope`'s records live in.
    fn sessions_base_of(&self, scope: &ProjectScope) -> Result<PathBuf, String> {
        sessions_base_for_user(&scope.os_user, Some(&self.tddy_data_dir)).ok_or_else(|| {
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
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        let metadata = match tddy_core::read_session_metadata(&session_dir) {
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
        match tddy_session_activity::idle_transitions::phase_of(metadata.activity_status.as_deref())
        {
            ActivityPhase::Active => TargetState::Busy,
            ActivityPhase::Gone => TargetState::Stopped,
            ActivityPhase::Idle => {
                let waits = tddy_core::pending_question::read_pending_question(&session_dir)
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
        let sessions_base = self.sessions_base_of(&automation.scope)?;
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        let metadata = tddy_core::read_session_metadata(&session_dir)
            .map_err(|e| format!("cannot read session {session_id}'s record: {e}"))?;
        let launch = self.session_launch.get().ok_or_else(|| {
            "this daemon's session host is not attached yet, so no turn can be delivered"
                .to_string()
        })?;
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
        let submit_key = terminal_submit_key(session_id, slot)?;
        paste_and_submit_to(&self.terminals, session_id, text, &submit_key)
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
            label: resolve_session_label(
                None,
                &sessions_base,
                &automation.created_by_session_id,
            ),
            kind: tddy_daemon_kernel::session_notification::SessionNotificationKind::AttentionRequired,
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
            at_unix_ms: tddy_daemon_kernel::now_unix_ms(),
        })
        .await;
        Ok(())
    }
}

impl ExecToolRpcHandler {
    /// The engine this handler was built with, if its host keeps automations.
    pub(crate) fn automation_engine(&self) -> Option<Arc<AutomationEngine>> {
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
async fn run(engine: Arc<AutomationEngine>, mut cues: tokio::sync::mpsc::Receiver<SessionEvent>) {
    let mut tick = tokio::time::interval(RUN_TICK);
    // A tick missed while a release ran is not caught up: the next tick runs whatever is due.
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = tick.tick() => engine.tick(tddy_daemon_kernel::now_unix_ms()).await,
            event = cues.recv() => match event {
                Some(event) => {
                    engine
                        .on_session_event(&event, tddy_daemon_kernel::now_unix_ms())
                        .await
                }
                // The trigger is gone: the bus that held it is gone with the daemon.
                None => return,
            },
        }
    }
}
