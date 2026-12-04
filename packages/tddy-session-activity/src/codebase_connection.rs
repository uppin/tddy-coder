//! A split-repo session's connection to its **codebase host** becomes activity.
//!
//! A split session runs its agent on one daemon and its codebase on another (the *codebase host*,
//! `codebase_daemon_instance_id`). When that host leaves the common room the agent's file, git and
//! LSP calls start failing with no explanation; an orchestrator watching the session learns
//! nothing until the agent stalls. This module turns the host's presence into two activities of
//! **the split session itself** — `disconnected` and `connected` — so any watch on the session (an
//! orchestrator's, the drawer's) sees them, exactly like its other activity.
//!
//! [`CodebaseConnectionWatcher`] holds no loop, no clock and no LiveKit handle. The daemon's
//! common-room discovery already produces peer snapshots (`CommonRoomPeerRegistry::sync_from_room`
//! → `HostRegistry::record_snapshot(seen, departed, now)`); the wiring hands each snapshot's
//! *visible* instance ids to [`CodebaseConnectionWatcher::on_peers`], and the outcome of calls to
//! the host (a host in the room whose RPC participant does not answer is just as gone) to
//! [`CodebaseConnectionWatcher::on_unanswered`] / [`CodebaseConnectionWatcher::on_answered`]. It
//! publishes one [`SessionNotificationSource::CodebaseConnection`] per **settled transition** per
//! subscribed session: `connected` on first establishment and on return, `disconnected` (with
//! the reason) only once the host has been away for the whole debounce — a flap publishes nothing.
//!
//! The record is the split session's own activity *and* visible to its watchers: the session's
//! agent hears it through its inbox self-watch (so it stops touching the repo while
//! disconnected), and an orchestrator watching the session sees it as `codebase_connection`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tddy_daemon_kernel::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};

use crate::session_notifications::SessionNotificationBus;
pub use crate::trunk_watch::SubscriberLiveness;

/// One split session whose codebase lives on another daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodebaseHostSubscription {
    pub session_id: String,
    pub os_user: String,
    pub project_id: String,
    /// The session's repo label (the drawer's label for it).
    pub label: String,
    /// The codebase host's daemon instance id.
    pub codebase_host: String,
}

/// Whether a codebase host answers this daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodebaseHostPresence {
    Connected,
    Disconnected,
}

/// Why a codebase host counts as disconnected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DisconnectReason {
    /// The host is no longer in the common room.
    LeftTheRoom,
    /// The host is in the room but did not answer an RPC (e.g. `DEADLINE_EXCEEDED` "peer in common
    /// room but RPC participant did not answer"); the text is the failure as the caller saw it.
    DidNotAnswer(String),
}

/// One transition of one codebase host, as the watcher settled it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodebaseHostTransition {
    /// The host answers — for the first time (`away_ms: None`) or again after being away.
    Connected {
        codebase_host: String,
        away_ms: Option<u64>,
    },
    /// The host stopped answering, and stayed away for the whole debounce.
    Disconnected {
        codebase_host: String,
        reason: DisconnectReason,
    },
}

/// How long a host must stay away before `disconnected` is announced. A host that comes back
/// inside it announces nothing at all — no flap reaches anyone.
pub const DEFAULT_DISCONNECT_DEBOUNCE_MS: u64 = 15_000;

/// The one line a transition reads as:
/// - `codebase host mac-studio connected`
/// - `codebase host mac-studio connected again after 2m 05s`
/// - `codebase host mac-studio disconnected: left the common room`
/// - `codebase host udoo disconnected: did not answer: <failure>`
pub fn codebase_connection_text(transition: &CodebaseHostTransition) -> String {
    match transition {
        CodebaseHostTransition::Connected {
            codebase_host,
            away_ms: None,
        } => format!("codebase host {codebase_host} connected"),
        CodebaseHostTransition::Connected {
            codebase_host,
            away_ms: Some(away_ms),
        } => format!(
            "codebase host {codebase_host} connected again after {}",
            away_duration(*away_ms)
        ),
        CodebaseHostTransition::Disconnected {
            codebase_host,
            reason,
        } => format!(
            "codebase host {codebase_host} disconnected: {}",
            reason_text(reason)
        ),
    }
}

/// `away_ms` as an operator reads a stopwatch: hours when there are any, minutes zero-padded once
/// hours appear, seconds always two digits — `45s`, `2m 05s`, `1h 02m 05s`.
fn away_duration(away_ms: u64) -> String {
    let seconds = away_ms / 1000;
    let (hours, rest) = (seconds / 3600, seconds % 3600);
    let (minutes, secs) = (rest / 60, rest % 60);
    if hours > 0 {
        format!("{hours}h {minutes:02}m {secs:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {secs:02}s")
    } else {
        format!("{secs}s")
    }
}

fn reason_text(reason: &DisconnectReason) -> String {
    match reason {
        DisconnectReason::LeftTheRoom => "left the common room".to_string(),
        DisconnectReason::DidNotAnswer(failure) => format!("did not answer: {failure}"),
    }
}

/// The activity a transition publishes on the split session itself. Its kind is
/// `AttentionRequired`: the session's own agent must act on both (stop touching the repo; resume).
pub fn codebase_connection_activity(
    subscription: &CodebaseHostSubscription,
    transition: &CodebaseHostTransition,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: subscription.session_id.clone(),
        os_user: subscription.os_user.clone(),
        label: subscription.label.clone(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::CodebaseConnection,
        text: codebase_connection_text(transition),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        activity: None,
        at_unix_ms,
    }
}

/// A cross-host watch could not follow `session_id` on `host` (the host is unreachable): the
/// `disconnected` record the watch's store keeps for that session instead of failing the whole
/// create / renew / wait. `os_user` and `label` are the watch owner's view of the session.
pub fn unreachable_host_activity(
    session_id: &str,
    os_user: &str,
    label: &str,
    host: &str,
    failure: &str,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: session_id.to_string(),
        os_user: os_user.to_string(),
        label: label.to_string(),
        kind: SessionNotificationKind::AttentionRequired,
        source: SessionNotificationSource::CodebaseConnection,
        text: codebase_connection_text(&CodebaseHostTransition::Disconnected {
            codebase_host: host.to_string(),
            reason: DisconnectReason::DidNotAnswer(failure.to_string()),
        }),
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        activity: None,
        at_unix_ms,
    }
}

/// One host's presence, as the watcher holds it.
enum Presence {
    /// Never seen answering, and never announced.
    Unknown,
    Connected,
    Away {
        since_unix_ms: u64,
        reason: DisconnectReason,
    },
}

struct HostState {
    presence: Presence,
    /// Whether a `disconnected` was announced for the current absence — a return after one is
    /// announced with how long the host was away; a return before it (a flap) announces nothing.
    disconnected_announced: bool,
}

impl HostState {
    fn unknown() -> Self {
        Self {
            presence: Presence::Unknown,
            disconnected_announced: false,
        }
    }
}

#[derive(Default)]
struct Inner {
    /// session id -> its subscription. One per live split session; a resume onto another host
    /// replaces the entry.
    sessions: HashMap<String, CodebaseHostSubscription>,
    /// codebase host -> its presence. Grows with the hosts sessions watch and the calls that
    /// report on them; pruned of hosts nobody watches when the watcher settles.
    hosts: HashMap<String, HostState>,
}

impl Inner {
    /// The hosts some subscription names.
    fn watched_hosts(&self) -> Vec<String> {
        self.sessions
            .values()
            .map(|session| session.codebase_host.clone())
            .collect()
    }

    /// One discovery snapshot for one watched host. A host that left because it stopped answering
    /// stays away even while it still shows in the room, until a call it answers says otherwise
    /// (`on_answered`) — presence in the room is not evidence that it answers.
    fn snapshot_of(
        &mut self,
        host: &str,
        visible: bool,
        now_unix_ms: u64,
        announced: &mut Vec<CodebaseHostTransition>,
    ) {
        let away_by_silence = matches!(
            self.hosts.get(host).map(|state| &state.presence),
            Some(Presence::Away {
                reason: DisconnectReason::DidNotAnswer(_),
                ..
            })
        );
        if visible {
            if !away_by_silence {
                self.sight_of(host, now_unix_ms, announced);
            }
        } else {
            self.absence_of(host, now_unix_ms);
        }
    }

    /// The host was seen or answered. First establishment announces `connected`; a return after a
    /// announced disconnect announces `connected again after <away>`; a return inside the debounce
    /// announces nothing.
    fn sight_of(
        &mut self,
        host: &str,
        now_unix_ms: u64,
        announced: &mut Vec<CodebaseHostTransition>,
    ) {
        let state = self
            .hosts
            .entry(host.to_string())
            .or_insert_with(HostState::unknown);
        match &state.presence {
            Presence::Unknown => {
                state.presence = Presence::Connected;
                announced.push(CodebaseHostTransition::Connected {
                    codebase_host: host.to_string(),
                    away_ms: None,
                });
            }
            Presence::Away { since_unix_ms, .. } => {
                let away_ms = now_unix_ms.saturating_sub(*since_unix_ms);
                state.presence = Presence::Connected;
                if state.disconnected_announced {
                    announced.push(CodebaseHostTransition::Connected {
                        codebase_host: host.to_string(),
                        away_ms: Some(away_ms),
                    });
                }
            }
            Presence::Connected => {}
        }
    }

    /// The host is missing from the room's snapshot: away since now (reason `LeftTheRoom`) unless
    /// already away — an `on_unanswered` host stays away even while it still shows in the room.
    fn absence_of(&mut self, host: &str, now_unix_ms: u64) {
        let state = self
            .hosts
            .entry(host.to_string())
            .or_insert_with(HostState::unknown);
        if matches!(state.presence, Presence::Connected) {
            state.presence = Presence::Away {
                since_unix_ms: now_unix_ms,
                reason: DisconnectReason::LeftTheRoom,
            };
            state.disconnected_announced = false;
        }
    }

    /// The host did not answer a call (`DidNotAnswer`): away since now unless already away — the
    /// earliest away time and the first reason win.
    fn silence_of(&mut self, host: &str, failure: &str, now_unix_ms: u64) {
        let state = self
            .hosts
            .entry(host.to_string())
            .or_insert_with(HostState::unknown);
        if matches!(state.presence, Presence::Away { .. }) {
            return;
        }
        state.presence = Presence::Away {
            since_unix_ms: now_unix_ms,
            reason: DisconnectReason::DidNotAnswer(failure.to_string()),
        };
        state.disconnected_announced = false;
    }

    /// The hosts away for at least `debounce_ms` without a `disconnected` yet, oldest first.
    fn due_disconnects(
        &mut self,
        debounce_ms: u64,
        now_unix_ms: u64,
    ) -> Vec<CodebaseHostTransition> {
        let mut hosts: Vec<String> = self.hosts.keys().cloned().collect();
        hosts.sort();
        let mut due = Vec::new();
        for host in hosts {
            let Some(state) = self.hosts.get_mut(&host) else {
                continue;
            };
            let Presence::Away {
                since_unix_ms,
                reason,
            } = &state.presence
            else {
                continue;
            };
            let since = *since_unix_ms;
            let reason = reason.clone();
            if now_unix_ms.saturating_sub(since) < debounce_ms || state.disconnected_announced {
                continue;
            }
            state.disconnected_announced = true;
            due.push(CodebaseHostTransition::Disconnected {
                codebase_host: host,
                reason,
            });
        }
        due
    }

    /// The sessions whose subscription names `host`.
    fn sessions_on<'a>(&'a self, host: &str) -> Vec<&'a CodebaseHostSubscription> {
        self.sessions
            .values()
            .filter(|session| session.codebase_host == host)
            .collect()
    }
}

/// Whether a follow's refusal needs its `unreachable_host_activity` record, given the text of the
/// newest `codebase_connection` record the log holds for that (session, host) — `None` when it
/// holds none. A refusal is recorded once: again only after the host has been announced as
/// connected again, so a renew that retries the follow does not spam the log with the same
/// refusal.
#[must_use]
pub fn follow_refusal_needs_recording(newest_record_text: Option<&str>) -> bool {
    !newest_record_text.is_some_and(|text| text.contains("disconnected"))
}

/// Whether a follow that succeeded needs its recovery record (`connected again`), given the text
/// of the newest `codebase_connection` record the log holds for that (session, host) — `None`
/// when it holds none. Only a follow recovering from a recorded refusal announces the return; a
/// first success was never announced as gone.
#[must_use]
pub fn follow_recovery_needed(newest_record_text: Option<&str>) -> bool {
    newest_record_text.is_some_and(|text| text.contains("disconnected"))
}

/// The daemon-wide watcher of every split session's codebase host.
pub struct CodebaseConnectionWatcher {
    liveness: Arc<dyn SubscriberLiveness>,
    debounce_ms: u64,
    inner: Mutex<Inner>,
    /// The queue of the watcher's one ordered delivery thread (see [`Self::offer`]). The thread
    /// ends when this sender is dropped with the watcher.
    delivery: std::sync::mpsc::Sender<(SessionNotification, std::sync::mpsc::Sender<()>)>,
}

impl CodebaseConnectionWatcher {
    pub fn new(
        bus: Arc<SessionNotificationBus>,
        liveness: Arc<dyn SubscriberLiveness>,
        debounce_ms: u64,
    ) -> Self {
        let (delivery, deliveries) =
            std::sync::mpsc::channel::<(SessionNotification, std::sync::mpsc::Sender<()>)>();
        let delivery_bus = Arc::clone(&bus);
        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(e) => {
                    log::warn!(
                        target: "tddy_daemon::codebase_connection",
                        "the codebase-connection delivery thread could not start its runtime: {e}"
                    );
                    return;
                }
            };
            // One thread, one runtime: deliveries stay in the order they were offered.
            while let Ok((notification, delivered)) = deliveries.recv() {
                runtime.block_on(delivery_bus.publish(notification));
                let _ = delivered.send(());
            }
        });
        Self {
            liveness,
            debounce_ms,
            inner: Mutex::new(Inner::default()),
            delivery,
        }
    }

    /// Watch `subscription`'s codebase host. Subscribing announces nothing; the first snapshot or
    /// answer that shows the host present announces `connected` (first establishment).
    /// Re-subscribing the same session replaces its subscription (a resume onto another host).
    pub fn subscribe(&self, subscription: CodebaseHostSubscription) {
        self.inner
            .lock()
            .unwrap()
            .sessions
            .insert(subscription.session_id.clone(), subscription);
    }

    /// Stop watching `session_id` (the session stopped, ended or was deleted).
    pub fn unsubscribe(&self, session_id: &str) {
        self.inner.lock().unwrap().sessions.remove(session_id);
    }

    /// One discovery snapshot: `visible` are the daemon instance ids in the common room now.
    /// A watched host missing from it is *away since now* (reason `LeftTheRoom`) unless already
    /// away. Settles and publishes what is due (see [`Self::settle`]) and answers it.
    pub fn on_peers(&self, visible: &[String], now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let announced = {
            let mut guard = self.inner.lock().unwrap();
            let visible: std::collections::HashSet<&str> =
                visible.iter().map(String::as_str).collect();
            let mut announced = Vec::new();
            for host in guard.watched_hosts() {
                guard.snapshot_of(
                    &host,
                    visible.contains(host.as_str()),
                    now_unix_ms,
                    &mut announced,
                );
            }
            announced
        };
        self.publish(&announced, now_unix_ms);
        let settled = self.settle(now_unix_ms);
        [announced, settled].concat()
    }

    /// A call to `host` failed although it may still be in the room (`DidNotAnswer`): the host is
    /// away since now unless already away. Settles and publishes what is due.
    pub fn on_unanswered(
        &self,
        host: &str,
        failure: &str,
        now_unix_ms: u64,
    ) -> Vec<CodebaseHostTransition> {
        {
            let mut guard = self.inner.lock().unwrap();
            guard.silence_of(host, failure, now_unix_ms);
        }
        self.settle(now_unix_ms)
    }

    /// A call to `host` succeeded: it answers again. Settles and publishes what is due.
    pub fn on_answered(&self, host: &str, now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let announced = {
            let mut guard = self.inner.lock().unwrap();
            let mut announced = Vec::new();
            guard.sight_of(host, now_unix_ms, &mut announced);
            announced
        };
        self.publish(&announced, now_unix_ms);
        let settled = self.settle(now_unix_ms);
        [announced, settled].concat()
    }

    /// Announce every host away for at least the debounce (`disconnected`, once) — the daemon calls
    /// it on a timer so a host that left and never sends another snapshot is still announced. One
    /// transition per host, published once per live session on it; sessions the liveness port
    /// reports gone are dropped.
    pub fn settle(&self, now_unix_ms: u64) -> Vec<CodebaseHostTransition> {
        let mut guard = self.inner.lock().unwrap();
        // A session the liveness port reports gone is dropped: it hears nothing from here on.
        guard
            .sessions
            .retain(|session_id, _| self.liveness.is_live(session_id));
        let announced = guard.due_disconnects(self.debounce_ms, now_unix_ms);
        // A host nobody watches holds no news: drop its state, so the map tracks the fleet a
        // session watches, not every peer ever seen.
        let watched: std::collections::HashSet<String> = guard
            .sessions
            .values()
            .map(|session| session.codebase_host.clone())
            .collect();
        guard.hosts.retain(|host, _| watched.contains(host));
        drop(guard);
        self.publish(&announced, now_unix_ms);
        announced
    }

    /// The hosts some live subscription names, sorted.
    pub fn watched_hosts(&self) -> Vec<String> {
        let mut hosts = self.inner.lock().unwrap().watched_hosts();
        hosts.sort();
        hosts.dedup();
        hosts
    }

    /// Publish every announced transition to each session watching its host.
    fn publish(&self, announced: &[CodebaseHostTransition], now_unix_ms: u64) {
        if announced.is_empty() {
            return;
        }
        let guard = self.inner.lock().unwrap();
        for transition in announced {
            let host = match transition {
                CodebaseHostTransition::Disconnected { codebase_host, .. }
                | CodebaseHostTransition::Connected { codebase_host, .. } => codebase_host,
            };
            for session in guard.sessions_on(host) {
                self.offer(codebase_connection_activity(
                    session,
                    transition,
                    now_unix_ms,
                ));
            }
        }
    }

    /// How long an announcement may hold its synchronous caller — a discovery tick on a runtime
    /// worker — before the caller moves on and the delivery finishes in the background. A
    /// subscriber that delivers over the network (an operator chat channel) can take seconds;
    /// the tick that announced must not wait for it.
    pub const OFFER_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

    /// Offer one notification to the bus's subscribers from synchronous code: the watcher is
    /// driven from a discovery tick and a peer-call path, neither of which can await. The delivery
    /// runs on the watcher's own ordered delivery thread (one thread, one current-thread
    /// runtime), and the caller waits at most [`Self::OFFER_WAIT`] for it: a subscriber that
    /// answers quickly still completes inside the call, while a subscriber delivering over a
    /// slow network (an operator chat channel) finishes in the background instead of holding
    /// the discovery tick — and with it a runtime worker — until it answers. Announcements are
    /// rare by construction (a settled transition), so the thread is not a hot path.
    fn offer(&self, notification: SessionNotification) {
        let (delivered, delivery_done) = std::sync::mpsc::channel::<()>();
        if self.delivery.send((notification, delivered)).is_err() {
            log::warn!(
                target: "tddy_daemon::codebase_connection",
                "the codebase-connection delivery thread is gone; the announcement was dropped"
            );
            return;
        }
        match delivery_done.recv_timeout(Self::OFFER_WAIT) {
            Ok(()) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => log::warn!(
                target: "tddy_daemon::codebase_connection",
                "an announcement is still being delivered after 250 ms; the discovery tick goes on"
            ),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => log::warn!(
                target: "tddy_daemon::codebase_connection",
                "the codebase-connection delivery thread is gone; the announcement may have been dropped"
            ),
        }
    }
}
