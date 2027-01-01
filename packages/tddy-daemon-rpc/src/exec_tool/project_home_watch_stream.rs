//! `WaitSessionWatchEvents` answered on this host (`#activity-wake` 4/5).
//!
//! The tool ([`tddy_tool_engine::project_home_watch_stream_tools`]) streams the caller's session
//! watches, `tddy_session_activity::session_watches`, for its project and OS user: each call
//! acknowledges what the stream printed, renews its lease and answers the next batch of what it
//! picks. It answers once it holds `max_events` events, `settle_ms` after its first event when that
//! is set, at once when there is a `lost` count or an ended watch to report, or when its window —
//! `timeout_ms` — elapses; while it waits it re-takes its batch whenever the notification bus
//! records something for the caller's project, and on a renewal tick that keeps the lease.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Map, Value};
use tddy_session_activity_api::api::project_notifications::ProjectNotifications;
use tddy_session_activity_api::api::project_notifications::{
    record_json_on, ProjectNotificationScope,
};
use tddy_session_activity_api::api::session_inbox::SessionFollowing;
use tddy_session_activity_api::api::session_waits::{WaitRegistration, WaitScope, WaitStopCause};
use tddy_session_activity_api::api::session_watches::{
    StreamBatch, StreamPick, StreamRefusal, WatchKind, WatchOwner,
};
use tddy_tool_engine::project_home_inbox_tools::NO_NOTIFICATION_LOG;
use tddy_tool_engine::project_home_watch_stream_tools::{
    ProjectHomeWatchStreamPort, WatchStreamRequest,
};
use tddy_tool_engine::project_home_watch_tools::NO_SESSION_WATCHES;
use tddy_worktree_service_rules::session_target::HomeCaller;
use tokio::time::Instant;

use super::watch_wake::wake_event_text;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

/// How often a held call re-takes its batch: it renews the stream's lease while it waits, well
/// inside the shortest lease a host is built with.
const RENEW_TICK: Duration = Duration::from_millis(100);

/// One `WaitSessionWatchEvents` call over this host's watches and log, held for `owner` — whose
/// answer excludes its own session's records while it waits. Shared by the port the project-home
/// role serves and by a session's own inbox watch (`#activity-wake` 5/5).
///
/// The call acknowledges once, on its first take: what a later take of the same call hands, the
/// caller has not seen until this call answers.
///
/// The call's stream **is a wait** (`docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md`): its
/// id is the wait's, registered on the call's first take for the call's window, renewed by the
/// same id's next call. While it holds, the call also selects on the wait's stop — a wait the
/// operator cancelled, the agent stopped, or a newer wait of the same owner replaced answers
/// `stopped` at once instead of holding on; a window that passes with nothing to hand answers
/// `stopped` with cause `timed_out`.
pub(super) async fn hold_and_take(
    watches: &dyn SessionFollowing,
    log: &dyn ProjectNotifications,
    owner: WatchOwner,
    exclude_session_id: String,
    request: WatchStreamRequest,
    this_host: String,
) -> Result<Value, String> {
    let deadline_unix_ms =
        tddy_daemon_kernel_api::api::now_unix_ms().saturating_add(request.timeout_ms);
    let deadline = Instant::now() + Duration::from_millis(request.timeout_ms);
    let settle = Duration::from_millis(request.settle_ms);
    // The wait's activity filter, validated here rather than stored: it narrows this call only.
    let activity = match &request.activity {
        Some(value) => Some(
            tddy_session_activity_rules::activity_filter::ActivityFilter::from_json(value)
                .map_err(|refusal| format!("activity filter refused: {refusal}"))?,
        ),
        None => None,
    };
    let pick = StreamPick {
        kinds: request
            .kinds
            .iter()
            .map(|name| WatchKind::parse(name).ok_or_else(|| format!("unknown kind {name}")))
            .collect::<Result<Vec<_>, _>>()?,
        session_ids: request.session_ids.clone(),
        max_events: request.max_events,
        activity,
    };
    let scope = WaitScope {
        watch_ids: request.watch_ids.clone(),
        session_ids: request.session_ids.clone(),
        kinds: pick.kinds.clone(),
    };
    let mut stream_id = request.stream_id.clone();
    let mut ack_seq = request.ack_seq;
    let mut settles_at: Option<Instant> = None;
    let mut registration: Option<WaitRegistration> = None;
    loop {
        let batch = match watches
            .take_stream_batch_picking(
                &owner,
                stream_id.as_deref(),
                &request.watch_ids,
                ack_seq.take(),
                &pick,
                tddy_daemon_kernel_api::api::now_unix_ms(),
            )
            .await
        {
            Ok(batch) => batch,
            // A newer wait of the same owner took these watches over: this stream's wait ended
            // replaced, and the answer says so instead of refusing.
            Err(StreamRefusal::Replaced { by_wait_id }) => {
                let wait_id = stream_id
                    .clone()
                    .expect("a replaced stream presented its id");
                return Ok(stopped_answer(
                    &wait_id,
                    &WaitStopCause::Replaced { by_wait_id },
                    watches,
                    &owner,
                    None,
                ));
            }
            Err(refusal) => return Err(refusal.to_string()),
        };
        stream_id = Some(batch.stream_id.clone());
        if registration.is_none() {
            registration = Some(watches.register_wait(
                &owner,
                &batch.stream_id,
                scope.clone(),
                deadline_unix_ms,
                tddy_daemon_kernel_api::api::now_unix_ms(),
            ));
        }
        let mut stop = watches.watch_wait_stop(&batch.stream_id);
        if let Some(cause) = stop.borrow().clone() {
            return Ok(stopped_answer(
                &batch.stream_id,
                &cause,
                watches,
                &owner,
                Some(batch.next_ack_seq),
            ));
        }
        let now = Instant::now();
        if settles_at.is_none() && !settle.is_zero() && !batch.events.is_empty() {
            settles_at = Some(now + settle);
        }
        let holds_enough = batch.events.len() >= request.max_events;
        let has_news = batch.lost > 0 || !batch.ended.is_empty();
        let settled = settles_at.is_some_and(|at| now >= at);
        if holds_enough || has_news || settled {
            return batch_answer(batch, registration.as_ref(), &this_host);
        }
        if now >= deadline {
            // The window is the wait's life: its expiry ends the wait with cause `timed_out`,
            // riding on the answer beside whatever the window did hand.
            let wait_id = batch.stream_id.clone();
            let mut answer = batch_answer(batch, registration.as_ref(), &this_host)?;
            answer
                .as_object_mut()
                .expect("a batch answer is an object")
                .insert(
                    "stopped".to_string(),
                    json!({ "wait_id": wait_id, "cause": "timed_out" }),
                );
            return Ok(answer);
        }
        // Hold until the log records something for the caller's project, the wait's stop
        // changes it, or the renewal tick: re-taking the batch then renews the lease while the
        // call is held.
        let until = settles_at.map_or(deadline, |at| at.min(deadline));
        let remaining = until.saturating_duration_since(now);
        let scope = ProjectNotificationScope {
            project_id: owner.project_id.clone(),
            os_user: owner.os_user.clone(),
            exclude_session_id: exclude_session_id.clone(),
            started_by: None,
        };
        let cursor = log.head_seq(&owner.project_id).to_string();
        tokio::select! {
            biased;
            changed = stop.changed() => {
                let cause_of_end = match changed {
                    Ok(()) => stop.borrow().clone(),
                    Err(_) => return Err("the wait's stop signal was closed".to_string()),
                };
                if let Some(cause) = cause_of_end {
                    return Ok(stopped_answer(
                        &batch.stream_id,
                        &cause,
                        watches,
                        &owner,
                        Some(batch.next_ack_seq),
                    ));
                }
            }
            _ = log.wait(&scope, &cursor, remaining) => {}
            _ = tokio::time::sleep(RENEW_TICK) => {}
        }
    }
}

/// The cause a stopped answer names on the wire, with the fields only some causes carry.
fn cause_json(cause: &WaitStopCause) -> Value {
    match cause {
        WaitStopCause::CancelledByUser { os_user } => {
            json!({ "cause": "cancelled_by_user", "os_user": os_user })
        }
        WaitStopCause::StoppedByAgent => json!({ "cause": "stopped_by_agent" }),
        WaitStopCause::TimedOut => json!({ "cause": "timed_out" }),
        WaitStopCause::Replaced { by_wait_id } => {
            json!({ "cause": "replaced", "by_wait_id": by_wait_id })
        }
    }
}

/// The answer a wait's end is: its `stopped` cause, the owner's waits still pending, and an
/// empty batch — what the batch had held stays pending on the watches for the next wait. The
/// `next_ack_seq` of the batch the call held last is answered so the caller's bookkeeping keeps;
/// `None` when no batch was ever taken.
fn stopped_answer(
    wait_id: &str,
    cause: &WaitStopCause,
    watches: &dyn SessionFollowing,
    owner: &WatchOwner,
    next_ack_seq: Option<u64>,
) -> Value {
    let other_wait_ids: Vec<String> = watches
        .pending_waits_of(owner, tddy_daemon_kernel_api::api::now_unix_ms())
        .into_iter()
        .map(|wait| wait.wait_id)
        .filter(|id| id != wait_id)
        .collect();
    let mut stopped = Map::new();
    stopped.insert("wait_id".to_string(), json!(wait_id));
    if let Some(fields) = cause_json(cause).as_object() {
        for (key, value) in fields {
            stopped.insert(key.clone(), value.clone());
        }
    }
    json!({
        "stream_id": wait_id,
        "wait_id": wait_id,
        "events": [],
        "lost": 0,
        "ended": [],
        "next_ack_seq": next_ack_seq,
        "other_wait_ids": other_wait_ids,
        "replaced": [],
        "stopped": stopped,
    })
}

#[async_trait]
impl ProjectHomeWatchStreamPort for DaemonProjectHome {
    async fn wait_watch_events(
        &self,
        home: &HomeCaller,
        request: WatchStreamRequest,
    ) -> Result<Value, String> {
        let watches = self
            .session_watches
            .as_deref()
            .ok_or_else(|| NO_SESSION_WATCHES.to_string())?;
        let log = self
            .notification_log
            .as_deref()
            .ok_or_else(|| NO_NOTIFICATION_LOG.to_string())?;
        let owner = WatchOwner {
            project_id: home.project_id.clone(),
            session_id: home.session_id.clone(),
            os_user: self.os_user.clone(),
        };
        hold_and_take(
            watches,
            log,
            owner,
            home.session_id.clone(),
            request,
            self.daemon_instance_id.clone(),
        )
        .await
    }

    async fn list_waits(&self, home: &HomeCaller) -> Result<Value, String> {
        let watches = self
            .session_watches
            .as_deref()
            .ok_or_else(|| NO_SESSION_WATCHES.to_string())?;
        let owner = WatchOwner {
            project_id: home.project_id.clone(),
            session_id: home.session_id.clone(),
            os_user: self.os_user.clone(),
        };
        let waits = watches
            .pending_waits_of(&owner, tddy_daemon_kernel_api::api::now_unix_ms())
            .into_iter()
            .map(|wait| {
                json!({
                    "wait_id": wait.wait_id,
                    "watch_ids": wait.scope.watch_ids,
                    "session_ids": wait.scope.session_ids,
                    "kinds": wait.scope.kinds.iter().map(|kind| kind.as_str()).collect::<Vec<_>>(),
                    "started_at_unix_ms": wait.started_at_unix_ms,
                    "deadline_unix_ms": wait.deadline_unix_ms,
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({ "waits": waits }))
    }

    async fn stop_wait(&self, home: &HomeCaller, wait_id: &str) -> Result<Value, String> {
        let watches = self
            .session_watches
            .as_deref()
            .ok_or_else(|| NO_SESSION_WATCHES.to_string())?;
        let owner = WatchOwner {
            project_id: home.project_id.clone(),
            session_id: home.session_id.clone(),
            os_user: self.os_user.clone(),
        };
        let stopped = watches
            .stop_own_wait(&owner, wait_id, tddy_daemon_kernel_api::api::now_unix_ms())
            .map_err(|refusal| refusal.to_string())?;
        let mut answer = Map::new();
        answer.insert("wait_id".to_string(), json!(stopped.wait_id));
        if let Some(fields) = cause_json(&stopped.cause).as_object() {
            for (key, value) in fields {
                answer.insert(key.clone(), value.clone());
            }
        }
        answer.insert("other_wait_ids".to_string(), json!(stopped.other_wait_ids));
        Ok(Value::Object(answer))
    }
}

/// A batch as the bare batch JSON: each event carries the monitor line's fields plus its record.
fn batch_json(batch: StreamBatch, this_host: &str) -> Result<Value, String> {
    let mut events = Vec::with_capacity(batch.events.len());
    for event in &batch.events {
        let record = &event.record;
        let mut object = Map::new();
        object.insert("seq".to_string(), json!(record.seq));
        object.insert("watch_ids".to_string(), json!(event.watch_ids));
        object.insert(
            "kind".to_string(),
            json!(WatchKind::of(record).map_or("event", WatchKind::as_str)),
        );
        object.insert("session_id".to_string(), json!(record.session_id));
        object.insert(
            "daemon_instance_id".to_string(),
            json!(record.daemon_instance_id.as_deref().unwrap_or(this_host)),
        );
        object.insert("session".to_string(), json!(record.label));
        object.insert("summary".to_string(), json!(wake_event_text(record)));
        if let Some(question) = &record.question {
            object.insert("request_id".to_string(), json!(question.request_id));
        }
        object.insert(
            "record".to_string(),
            record_json_on(record, this_host)
                .map_err(|e| format!("serialize a notification record: {e}"))?,
        );
        events.push(Value::Object(object));
    }
    let ended = batch
        .ended
        .iter()
        .map(|end| {
            serde_json::to_value(end.reason)
                .map(|reason| json!({ "watch_id": end.watch_id, "reason": reason }))
                .map_err(|e| format!("serialize a watch end: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({
        "stream_id": batch.stream_id,
        "events": events,
        "lost": batch.lost,
        "ended": ended,
        "next_ack_seq": batch.next_ack_seq,
    }))
}

/// A batch as the tool answers it: each event carries the monitor line's fields plus its record,
/// and the wait's registration rides beside them.
fn batch_answer(
    batch: StreamBatch,
    registration: Option<&WaitRegistration>,
    this_host: &str,
) -> Result<Value, String> {
    let mut answer = batch_json(batch, this_host)?;
    let object = answer.as_object_mut().expect("a batch answer is an object");
    object.insert(
        "wait_id".to_string(),
        json!(registration
            .map(|registration| registration.wait.wait_id.clone())
            .or_else(|| object
                .get("stream_id")
                .and_then(Value::as_str)
                .map(str::to_string))
            .expect("a batch carries the stream's id")),
    );
    object.insert(
        "other_wait_ids".to_string(),
        json!(registration
            .map(|registration| registration.other_wait_ids.clone())
            .unwrap_or_default()),
    );
    object.insert(
        "replaced".to_string(),
        json!(registration
            .map(|registration| registration
                .replaced
                .iter()
                .map(|replaced| json!({
                    "wait_id": replaced.wait_id,
                    "watch_ids": replaced.watch_ids,
                }))
                .collect::<Vec<_>>())
            .unwrap_or_default()),
    );
    Ok(answer)
}
