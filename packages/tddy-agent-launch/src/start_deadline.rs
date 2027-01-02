//! The deadline a whole session start runs under (`session_start_timeout_secs`, 600 s by default).
//!
//! Every wait inside a start has a bound of its own — a supervisor call, a clone's progress, an ACP
//! `open_session` — but a start strings many of them together, and some steps (a worktree cut, an
//! index build) have none. [`StartDeadline`] bounds the whole: when it expires the start's
//! cancellation token is cancelled, exactly as a caller's cancel would, and the start is given
//! [`START_CANCEL_GRACE`] to stop at its next checkpoint. A start that comes back with a session
//! inside the grace has that session undone by the caller's `undo`; one that does not come back is
//! dropped. A start its caller cancels gets the same grace and the same undo, and ends cancelled, or
//! with what the undo says when it fails. When the deadline expired, the caller gets `DEADLINE_EXCEEDED` naming the step ([`StartStep`]) the start
//! had begun and not ended when the deadline expired, as its progress reported it, with what the
//! step said it waits on (`key_unlock` names the key).
//!
//! Feature docs: docs/ft/daemon/session-agent-roster.md (A start has a deadline)

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use tddy_rpc::Status;
use tddy_service_interface::proto::session::start_phase::{Boundary, Step as StartStep};
use tddy_service_interface::proto::session::start_session_event::Event;
use tddy_service_interface::proto::session::{StartPhase, StartSessionEvent};
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// How long a start whose deadline expired is given, once cancelled, to come back with what it
/// created so it can be undone. A start still running after this is dropped.
pub const START_CANCEL_GRACE: Duration = Duration::from_secs(30);

/// The time a start's deadline and grace are measured on: the runtime's clock in production
/// ([`RuntimeStartClock`]). A test of what happens past a deadline gives the host a clock it moves
/// itself, so the deadline passes when the test says, not after a real-time wait
/// (`#bazel-rust-2` 16/19).
pub trait StartClock: Send + Sync {
    /// Now, on this clock.
    fn now(&self) -> Instant;

    /// Resolves once this clock reads `until` or later.
    fn sleep_until(&self, until: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// The runtime's clock (`tokio::time`).
#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeStartClock;

impl StartClock for RuntimeStartClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep_until(&self, until: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep_until(until))
    }
}

/// The bound one session start runs under.
#[derive(Clone)]
pub struct StartDeadline {
    deadline: Duration,
    cancel_grace: Duration,
    clock: Arc<dyn StartClock>,
}

impl std::fmt::Debug for StartDeadline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StartDeadline")
            .field("deadline", &self.deadline)
            .field("cancel_grace", &self.cancel_grace)
            .finish_non_exhaustive()
    }
}

impl StartDeadline {
    /// A start bounded by `deadline` (the daemon passes `DaemonConfig::session_start_timeout`),
    /// with [`START_CANCEL_GRACE`] to come back once cancelled.
    pub fn new(deadline: Duration) -> StartDeadline {
        StartDeadline {
            deadline,
            cancel_grace: START_CANCEL_GRACE,
            clock: Arc::new(RuntimeStartClock),
        }
    }

    /// This deadline measured on `clock` instead of the runtime's.
    pub fn on_clock(mut self, clock: Arc<dyn StartClock>) -> StartDeadline {
        self.clock = clock;
        self
    }

    /// This deadline with `grace` instead of [`START_CANCEL_GRACE`].
    pub fn with_cancel_grace(mut self, grace: Duration) -> StartDeadline {
        self.cancel_grace = grace;
        self
    }

    /// Run `start` under this deadline.
    ///
    /// `start` is handed the sink it reports its progress to: every event reaches `progress`
    /// unchanged, and the phases it begins and ends are how the deadline knows which step was
    /// running — also when `progress` reports nowhere (the unary start). `cancel` is the start's own
    /// token, cancelled when the deadline expires. `undo` is run on a start that returned a session
    /// during the grace after its deadline expired or its caller cancelled it, so the start leaves
    /// nothing behind. What it answers when it could not is how a cancelled start ends: the caller
    /// must not read a clean cancel while the session is still there.
    ///
    /// Returns `start`'s own result when it finished in time; otherwise `DEADLINE_EXCEEDED` naming
    /// the deadline and the running step. Every event the start reported is relayed before this
    /// returns.
    pub async fn run<T, S, SF, U, UF>(
        &self,
        progress: &AttachmentProgressSink,
        cancel: &CancellationToken,
        start: S,
        undo: U,
    ) -> Result<T, Status>
    where
        S: FnOnce(AttachmentProgressSink) -> SF,
        SF: Future<Output = Result<T, Status>>,
        U: FnOnce(T) -> UF,
        UF: Future<Output = Result<(), Status>>,
    {
        let (events, received) = tokio::sync::mpsc::unbounded_channel();
        let mut relay = Relay {
            received,
            progress,
            running: None,
            running_detail: String::new(),
            in_flight: Vec::new(),
        };
        // Boxed so that dropping a start that ignores its cancel is an explicit `drop` below.
        let mut start = Box::pin(start(AttachmentProgressSink::streaming(events)));

        let clock = &*self.clock;
        let expires_at = clock.now() + self.deadline;
        let finished = run_until(clock, start.as_mut(), expires_at, &mut relay, cancel).await;
        relay.drain();
        match finished {
            Until::Finished(result) => result,
            Until::Cancelled => {
                // The caller's cancel (`TaskService.CancelTask`), not ours. The start has the
                // same grace a deadline-expired one has to come back with what it created, so
                // what it made can be undone; a start that ignores the cancel is dropped, which
                // stops what it still runs (a dropped Coder call stops its command on the
                // workspace).
                let grace_ends_at = clock.now() + self.cancel_grace;
                let outcome = run_until(
                    clock,
                    start.as_mut(),
                    grace_ends_at,
                    &mut relay,
                    &CancellationToken::new(),
                )
                .await;
                relay.drain();
                match outcome {
                    Until::Finished(Ok(session)) => {
                        undo(session).await?;
                        Err(cancelled_status())
                    }
                    Until::Finished(Err(status)) => Err(status),
                    Until::Expired | Until::Cancelled => {
                        drop(start);
                        Err(cancelled_status())
                    }
                }
            }
            Until::Expired => {
                // The step and the call in flight are read at expiry: what the start does during
                // the grace is not what it was doing when the deadline hit.
                let running = relay.running;
                let running_detail = std::mem::take(&mut relay.running_detail);
                let in_flight = relay.in_flight.last().cloned();
                cancel.cancel();
                let grace_ends_at = clock.now() + self.cancel_grace;
                match run_until(
                    clock,
                    start.as_mut(),
                    grace_ends_at,
                    &mut relay,
                    &CancellationToken::new(),
                )
                .await
                {
                    Until::Finished(Ok(session)) => {
                        // The deadline is the caller's answer, and it cannot carry this too.
                        if let Err(status) = undo(session).await {
                            log::error!(
                                "StartSession: a start that overran its deadline was not fully undone: {}",
                                status.message
                            );
                        }
                    }
                    Until::Finished(Err(status)) => {
                        log::debug!(
                            "a start's own refusal after its deadline is not reported: {status:?}"
                        )
                    }
                    _ => drop(start),
                }
                relay.drain();
                Err(deadline_exceeded(
                    self.deadline,
                    running,
                    &running_detail,
                    in_flight,
                ))
            }
        }
    }
}

/// The caller's cancel of a start, after its grace has run.
fn cancelled_status() -> Status {
    Status::cancelled("the session start was cancelled")
}

/// How `run_until` ended.
enum Until<T, E> {
    /// `start` returned.
    Finished(Result<T, E>),
    /// `until` passed first.
    Expired,
    /// `cancel` was cancelled first.
    Cancelled,
}

/// Polls `start` until it returns, `until` passes or `cancel` is cancelled, relaying what it
/// reports as it goes. The start is polled in the calling task, so the events it reported before
/// any outcome are on the relay's channel and the phase the relay tracks is current when this
/// returns.
async fn run_until<T, SF>(
    clock: &dyn StartClock,
    mut start: Pin<&mut SF>,
    until: Instant,
    relay: &mut Relay<'_>,
    cancel: &CancellationToken,
) -> Until<T, Status>
where
    SF: Future<Output = Result<T, Status>>,
{
    let mut timer = clock.sleep_until(until);
    loop {
        tokio::select! {
            biased;
            result = start.as_mut() => return Until::Finished(result),
            Some(item) = relay.received.recv() => relay.forward(item),
            () = timer.as_mut() => return Until::Expired,
            () = cancel.cancelled() => return Until::Cancelled,
        }
    }
}

/// Carries a start's events to the caller's sink and tracks the step the start is on: the one it
/// has begun and not yet ended.
///
/// The events are read from the channel by the task that runs the start, not by a forwarding task,
/// so the step named when the deadline expires is exact. A forwarding task would lag the timer by
/// however long it took to be scheduled. The channel is never awaited to close: a leftover task
/// that still holds a sink clone can only send into a channel nobody reads once `run` returns.
struct Relay<'a> {
    received: UnboundedReceiver<Result<StartSessionEvent, Status>>,
    progress: &'a AttachmentProgressSink,
    running: Option<StartStep>,
    /// What the running step says it waits on, when it said (`STEP_KEY_UNLOCK` names the key);
    /// empty when it said nothing.
    running_detail: String,
    /// The remote calls the start began and has not reported the end of, oldest first — what a
    /// deadline that expires mid-call names as what the start was waiting on.
    in_flight: Vec<InFlight>,
}

/// One still-running remote call, as the deadline's message names it.
#[derive(Clone)]
struct InFlight {
    id: u64,
    host: String,
    command: String,
    last_line: String,
}

impl Relay<'_> {
    /// Passes one event on, unchanged, and tracks its phase. A closed caller stream is ignored, as
    /// [`AttachmentProgressSink`] ignores it.
    fn forward(&mut self, item: Result<StartSessionEvent, Status>) {
        if let Ok(StartSessionEvent {
            event: Some(Event::Phase(phase)),
        }) = &item
        {
            self.track(phase);
        }
        if let Ok(StartSessionEvent {
            event: Some(Event::RemoteCallActivity(activity)),
        }) = &item
        {
            use tddy_service_interface::proto::session::start_remote_call_activity::Activity;
            match &activity.activity {
                Some(Activity::Started(started)) => self.in_flight.push(InFlight {
                    id: activity.call_id,
                    host: started.host.clone(),
                    command: started.command.clone(),
                    last_line: String::new(),
                }),
                Some(Activity::StderrLine(line)) => {
                    if let Some(call) = self
                        .in_flight
                        .iter_mut()
                        .find(|call| call.id == activity.call_id)
                    {
                        call.last_line = line.clone();
                    }
                }
                None => {}
            }
        }
        if let Ok(StartSessionEvent {
            event: Some(Event::RemoteCall(call)),
        }) = &item
        {
            self.in_flight
                .retain(|in_flight| in_flight.id != call.call_id);
        }
        if let Some(tx) = &self.progress.tx {
            let _ = tx.send(item);
        }
    }

    /// Relays everything the start has already reported, so none of it is still in flight when
    /// `run` returns.
    fn drain(&mut self) {
        while let Ok(item) = self.received.try_recv() {
            self.forward(item);
        }
    }

    fn track(&mut self, phase: &StartPhase) {
        let (Ok(step), Ok(boundary)) = (
            StartStep::try_from(phase.step),
            Boundary::try_from(phase.boundary),
        ) else {
            return;
        };
        match boundary {
            Boundary::Begin => {
                self.running = Some(step);
                self.running_detail.clone_from(&phase.detail);
            }
            Boundary::End if self.running == Some(step) => {
                self.running = None;
                self.running_detail.clear();
            }
            _ => {}
        }
    }
}

/// `DEADLINE_EXCEEDED`, naming the deadline, the step the start was on when it expired, and the
/// remote call it was still waiting on, with the last line that call said.
fn deadline_exceeded(
    deadline: Duration,
    running: Option<StartStep>,
    running_detail: &str,
    in_flight: Option<InFlight>,
) -> Status {
    let on = match running {
        Some(step) if running_detail.is_empty() => {
            format!("it was on its {} step", step_name(step))
        }
        Some(step) => format!("it was on its {} step: {running_detail}", step_name(step)),
        None => "no step was running".to_string(),
    };
    let waiting = match in_flight {
        Some(InFlight {
            host,
            command,
            last_line,
            ..
        }) if last_line.is_empty() => {
            format!("; `{command}` on {host} was still running")
        }
        Some(InFlight {
            host,
            command,
            last_line,
            ..
        }) => format!("; `{command}` on {host} was still running, last saying: {last_line}"),
        None => String::new(),
    };
    Status::deadline_exceeded(format!(
        "the session start did not finish within {deadline:?}; {on}{waiting}"
    ))
}

/// The lowercase word for a step, as the daemon's messages name it: `STEP_WORKTREE` is `worktree`.
fn step_name(step: StartStep) -> String {
    let proto_name = step.as_str_name();
    proto_name
        .strip_prefix("STEP_")
        .unwrap_or(proto_name)
        .to_ascii_lowercase()
}
