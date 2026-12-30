//! `host` activities: what changed for a host on a session's roster, as one-line notifications to
//! the roster's owner (its own activity). Derived from successive roster views (so a change made
//! in Coder's own UI is seen on the next poll) and from start/stop task endings.
//!
//! Text forms: `host <label> (<kind>) shutdown scheduled for 18:30`, `… shutdown extended to 18:30
//! (was 17:30)`, `… shutdown cancelled (was 17:30)`, `… added to the roster`, `… started`, `…
//! stopped`, `… unreachable: <reason>`, `… reachable again after 3m`, `… start task <id> finished
//! (exit 0)`, `… stop task <id> failed: <message>` (times in UTC, `HH:MM`).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md

pub mod events;

use std::collections::HashMap;
use std::sync::Arc;

use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tddy_host_service_api::api::host_lifecycle::{HOST_START_TASK_KIND, HOST_STOP_TASK_KIND};
use tddy_session_activity_api::api::notification_publisher::NotificationPublisher;
use tddy_task_api::api::{TaskRegistryEvent, TaskStatus, Tasks, LABEL_HOST};

use crate::activity::events::diff_roster_views;
use crate::activity::events::host_activity;
use crate::activity::events::host_ref;
use crate::activity::events::HostEvent;
use crate::activity::events::TaskEnding;
use crate::activity::events::UnreachableDebounce;
use crate::activity::events::DEFAULT_UNREACHABLE_DEBOUNCE_MS;
use crate::model::RosterUpdate;
use crate::roster::HostRoster;

/// Who a roster belongs to, for the notification's `os_user` and `label`.
pub trait SessionOwners: Send + Sync {
    /// The owner's OS user and the session's display label.
    fn owner_of(&self, session_id: &str) -> Option<(String, String)>;
}

/// Publishes the `host` activities of every roster's updates and of start/stop task endings.
pub struct HostActivityPublisher {
    roster: Arc<HostRoster>,
    tasks: Arc<dyn Tasks>,
    /// The sink the activities are raised onto, generic over the notification it delivers — the
    /// daemon's notification bus, linked behind the interface's port by the wiring.
    publisher: Arc<dyn NotificationPublisher<SessionNotification>>,
    owners: Arc<dyn SessionOwners>,
}

impl HostActivityPublisher {
    pub fn new(
        roster: Arc<HostRoster>,
        tasks: Arc<dyn Tasks>,
        publisher: Arc<dyn NotificationPublisher<SessionNotification>>,
        owners: Arc<dyn SessionOwners>,
    ) -> Self {
        Self {
            roster,
            tasks,
            publisher,
            owners,
        }
    }

    /// Follow the roster's updates and the registry's task endings until the returned task is aborted.
    ///
    /// Every roster update is diffed (`diff_roster_views`) with a debounce held per session, a
    /// manual add is told as `added to the roster`, and every event is published on the bus for
    /// the roster's owner — a roster with no owner delivers to nobody. Every lifecycle task
    /// (`host_start` / `host_stop`) that reaches a terminal status is told to its session's
    /// roster owner; a cancelled one announces nothing, since whoever cancelled it acted
    /// deliberately and the text forms have no `cancelled` wording.
    ///
    /// Both subscriptions are taken here, synchronously: a `tokio::spawn`ed body is first polled
    /// only when its caller yields, and a roster update sent in between would be lost. An update
    /// from a poll that started before the publisher does exists — `view` publishes the first
    /// change a session's roster ever shows.
    ///
    /// Timestamps come from the roster's clock — the clock that timed the views being diffed —
    /// so a test's manual clock times these notifications too.
    pub fn spawn(self) -> tokio::task::JoinHandle<()> {
        let mut roster_updates = self.roster.subscribe();
        let mut task_events = self.tasks.subscribe_list();
        tokio::spawn(async move {
            let mut debounces: HashMap<String, UnreachableDebounce> = HashMap::new();
            loop {
                tokio::select! {
                    update = roster_updates.recv() => match update {
                        Ok(update) => self.on_roster_update(update, &mut debounces).await,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(behind)) => {
                            log::warn!(
                                "the host-activity publisher fell {behind} roster updates behind; \
                                 the missed ones are lost"
                            );
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    },
                    event = task_events.recv() => match event {
                        Ok(event) => self.on_task_event(event).await,
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(behind)) => {
                            log::warn!(
                                "the host-activity publisher fell {behind} task events behind; \
                                 the missed ones are lost"
                            );
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    },
                }
            }
        })
    }

    async fn on_roster_update(
        &self,
        update: RosterUpdate,
        debounces: &mut HashMap<String, UnreachableDebounce>,
    ) {
        let now_unix_ms = self.roster.deps.clock.now_unix_ms();
        let debounce = debounces
            .entry(update.session_id.clone())
            .or_insert_with(|| UnreachableDebounce::new(DEFAULT_UNREACHABLE_DEBOUNCE_MS));
        let mut events =
            diff_roster_views(&update.previous, &update.current, now_unix_ms, debounce);
        if let Some(host_id) = &update.manual_add {
            if let Some(view) = update
                .current
                .iter()
                .find(|view| view.entry.host_id == *host_id)
            {
                events.push(HostEvent::AddedManually {
                    host: host_ref(view),
                });
            }
        }
        let Some((os_user, label)) = self.owners.owner_of(&update.session_id) else {
            // Nobody owns this roster: its changes are delivered to nobody, never guessed.
            return;
        };
        for event in &events {
            self.publisher
                .publish(host_activity(
                    &update.session_id,
                    &os_user,
                    &label,
                    event,
                    now_unix_ms,
                ))
                .await;
        }
    }

    /// One registry event: a `host_start` / `host_stop` task that reached a terminal status is
    /// told to its session's roster owner. The session the task carries is the one that started
    /// it through the roster's lifecycle port, so its owner hears the ending without re-checking
    /// that the host is still on the roster. The host's label and kind come from that session's
    /// last roster view; a host the view does not hold (it left, or the roster was never viewed)
    /// cannot be described, so the ending is skipped with a debug line rather than told in a
    /// made-up shape.
    async fn on_task_event(&self, event: TaskRegistryEvent) {
        let handle = match event {
            TaskRegistryEvent::Added(handle) | TaskRegistryEvent::Updated(handle) => handle,
            TaskRegistryEvent::Removed(_) => return,
        };
        let operation = match handle.kind.as_str() {
            HOST_START_TASK_KIND => "start",
            HOST_STOP_TASK_KIND => "stop",
            _ => return,
        };
        let outcome = match handle.status() {
            TaskStatus::Completed { exit_code } => {
                // A completed lifecycle task that reported no exit code succeeded; `0` is the
                // shell's success code.
                TaskEnding::Finished(exit_code.unwrap_or(0))
            }
            TaskStatus::Failed { message } => TaskEnding::Failed(message),
            // A cancelled start or stop was cancelled by someone who knows: announcing it would
            // dress a deliberate act as a host outcome. `Pending` / `Running` are not endings.
            TaskStatus::Cancelled | TaskStatus::Pending | TaskStatus::Running => return,
        };
        let Some(host_id) = handle.labels().0.get(LABEL_HOST) else {
            log::debug!(
                "the lifecycle task {} carries no `{LABEL_HOST}` label; its ending is not told",
                handle.id.0
            );
            return;
        };
        let view = self
            .roster
            .last_view_of(&handle.session_id, host_id)
            .as_ref()
            .map(host_ref);
        let Some(host) = view else {
            log::debug!(
                "the lifecycle task {} ended for {host_id}, which session {}'s roster does not \
                 hold; the ending is not told",
                handle.id.0,
                handle.session_id
            );
            return;
        };
        let Some((os_user, label)) = self.owners.owner_of(&handle.session_id) else {
            // Nobody owns the session that started the task: its ending is delivered to nobody.
            return;
        };
        let event = match outcome {
            TaskEnding::Finished(exit_code) => HostEvent::LifecycleTaskFinished {
                host,
                task_id: handle.id.0.clone(),
                kind: operation.to_string(),
                exit_code,
            },
            TaskEnding::Failed(message) => HostEvent::LifecycleTaskFailed {
                host,
                task_id: handle.id.0.clone(),
                kind: operation.to_string(),
                message,
            },
        };
        let now_unix_ms = self.roster.deps.clock.now_unix_ms();
        self.publisher
            .publish(host_activity(
                &handle.session_id,
                &os_user,
                &label,
                &event,
                now_unix_ms,
            ))
            .await;
    }
}
