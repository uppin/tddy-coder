//! Item state from a session on a Coder target (`#queue-truth` 5/12). No daemon runs there: the
//! daemon that holds the session reads the target's item-state file with short, bounded reads and
//! writes what changed through the door — this daemon's, or cross-host-sync's route behind the same
//! port when the queue is elsewhere. The same read measures the hook log against the follower, so a
//! stalled follower shows on the item and is told to the operator.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use tddy_changeset_api::api::changeset::BadgeTone;
use tddy_changeset_api::api::target_item_state::{parse_target_state, TargetSignal};
use tddy_work_queue_rules::item_signals::{SignalValue, SignalWrite};
use tddy_work_queue_rules::target_staleness::{
    stalled_text, FeedChange, FeedObservation, FeedWatch, SESSION_EVENTS_KEY,
};

use crate::api::state_sync::{
    FeedAnnouncement, FeedAnnouncer, FollowerProgress, QueueStateSync, SessionItemRef,
    StateSyncError, TargetFiles, TargetReconcile,
};

/// The keys under this prefix are the daemon's own (`session.lifecycle`, `session.events`): a state
/// file naming one is refused, so a target cannot forge the daemon's view of its session.
const DAEMON_KEY_PREFIX: &str = "session.";

/// The source a target's state is written as.
pub const TARGET_STATE_SOURCE: &str = "target-state";

/// One target session's reconciler; the daemon runs [`Self::reconcile`] every 15 s and on every
/// line its follower delivers.
pub struct TargetStateReconciler {
    session_id: String,
    item: SessionItemRef,
    files: Arc<dyn TargetFiles>,
    follower: Arc<dyn FollowerProgress>,
    door: Arc<dyn QueueStateSync>,
    announcer: Arc<dyn FeedAnnouncer>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    feed: Mutex<FeedWatch>,
    /// What the door was last given, so a pass that finds the same writes nothing — for a queue on
    /// another daemon, every write is a batch in the outbox.
    applied: Mutex<Applied>,
}

/// What a reconciler has written to the door and had applied.
#[derive(Default)]
struct Applied {
    /// When the feed's stall began, or `None` when it was told to be flowing.
    feed: Option<Option<u64>>,
    /// The signals the state file held.
    signals: Option<Vec<SignalWrite>>,
}

/// What a reconciler is built from.
pub struct TargetStateParts {
    pub session_id: String,
    pub item: SessionItemRef,
    pub files: Arc<dyn TargetFiles>,
    pub follower: Arc<dyn FollowerProgress>,
    pub door: Arc<dyn QueueStateSync>,
    pub announcer: Arc<dyn FeedAnnouncer>,
    pub clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl TargetStateReconciler {
    pub fn new(parts: TargetStateParts) -> Self {
        Self {
            session_id: parts.session_id,
            item: parts.item,
            files: parts.files,
            follower: parts.follower,
            door: parts.door,
            announcer: parts.announcer,
            clock: parts.clock,
            feed: Mutex::new(FeedWatch::default()),
            applied: Mutex::default(),
        }
    }

    /// One pass: measure the feed and show or clear a stall; read the state file and write what
    /// changed. A state file this daemon cannot read is an error, and none of it is applied; the
    /// feed's own signal is written first and still. A stall or its end is announced once, before
    /// the write, so a failing door never keeps it from being heard.
    pub async fn reconcile(&self) -> Result<(), StateSyncError> {
        let now = (self.clock)();
        let state = self.files.read_state_file().await;
        let size = self.files.hook_log_size().await;
        let observation = match (&state, &size) {
            (Err(reason), _) | (_, Err(reason)) => FeedObservation::ReadFailed {
                reason: reason.clone(),
            },
            (_, Ok(log_size)) => FeedObservation::Read {
                log_size: *log_size,
                follower_offset: self.follower.offset(),
            },
        };
        let (change, stalled_since) = {
            let mut feed = self.feed.lock().unwrap();
            let change = feed.observe(now, &observation);
            (change, feed.stall.as_ref().map(|(since, _)| *since))
        };
        if let Some(change) = &change {
            self.announcer.announce(self.announcement(change)).await;
        }

        // The feed's signal goes in a batch of its own: a state file the door refuses must not
        // hide a stall.
        if self.applied.lock().unwrap().feed != Some(stalled_since) {
            self.door
                .apply(
                    &self.item,
                    &[feed_signal(stalled_since)],
                    TARGET_STATE_SOURCE,
                )
                .await?;
            self.applied.lock().unwrap().feed = Some(stalled_since);
        }
        let Ok(text) = &state else {
            return Ok(());
        };
        let current = state_file_signals(text.as_deref())?;
        let Some(writes) = self.writes_changing_to(&current) else {
            return Ok(());
        };
        if !writes.is_empty() {
            self.door
                .apply(&self.item, &writes, TARGET_STATE_SOURCE)
                .await?;
        }
        self.applied.lock().unwrap().signals = Some(current);
        Ok(())
    }

    /// The writes that take the item from the signals last applied to `current` — each signal set,
    /// each key the file no longer holds cleared — or `None` when `current` is what was applied.
    fn writes_changing_to(&self, current: &[SignalWrite]) -> Option<Vec<SignalWrite>> {
        let applied = self.applied.lock().unwrap();
        if applied.signals.as_deref() == Some(current) {
            return None;
        }
        let dropped = applied
            .signals
            .iter()
            .flatten()
            .filter(|before| current.iter().all(|now| now.key != before.key))
            .map(|before| clear_signal(before.key.clone()));
        Some(current.iter().cloned().chain(dropped).collect())
    }

    fn announcement(&self, change: &FeedChange) -> FeedAnnouncement {
        match change {
            FeedChange::Stalled {
                since_unix_ms,
                reason,
            } => FeedAnnouncement::Stalled {
                session_id: self.session_id.clone(),
                since_unix_ms: *since_unix_ms,
                reason: reason.clone(),
            },
            FeedChange::Recovered => FeedAnnouncement::Recovered {
                session_id: self.session_id.clone(),
            },
        }
    }
}

/// The signals a state file's text holds, each as a write that sets it; none for an absent file.
/// Refused, naming why, when the text is not the format or names a key of the daemon's own.
fn state_file_signals(text: Option<&str>) -> Result<Vec<SignalWrite>, StateSyncError> {
    let Some(text) = text else {
        return Ok(Vec::new());
    };
    let signals = parse_target_state(text)
        .map_err(|e| StateSyncError::Refused(e.to_string()))?
        .signals;
    if let Some(own) = signals
        .iter()
        .find(|signal| signal.key.starts_with(DAEMON_KEY_PREFIX))
    {
        return Err(StateSyncError::Refused(format!(
            "the state file names {}, a key of the daemon's own",
            own.key
        )));
    }
    Ok(signals.into_iter().map(set_signal).collect())
}

/// The feed's signal: `events stalled since …` in danger while stalled, cleared otherwise.
fn feed_signal(stalled_since_unix_ms: Option<u64>) -> SignalWrite {
    SignalWrite {
        key: SESSION_EVENTS_KEY.to_string(),
        value: stalled_since_unix_ms.map(|since| SignalValue {
            text: stalled_text(since),
            tone: BadgeTone::Danger,
        }),
    }
}

fn set_signal(signal: TargetSignal) -> SignalWrite {
    SignalWrite {
        key: signal.key,
        value: Some(SignalValue {
            text: signal.text,
            tone: signal.tone,
        }),
    }
}

fn clear_signal(key: String) -> SignalWrite {
    SignalWrite { key, value: None }
}

#[async_trait]
impl TargetReconcile for TargetStateReconciler {
    async fn reconcile(&self) -> Result<(), StateSyncError> {
        TargetStateReconciler::reconcile(self).await
    }
}
