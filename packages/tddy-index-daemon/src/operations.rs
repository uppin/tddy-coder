//! What each RPC actually does, so `service.rs` stays a routing table.
//!
//! Three facts shape every function here.
//!
//! The restructuring library is **synchronous** and reaches its language server through
//! `Handle::current().block_on`, so its entry points run inside [`tokio::task::spawn_blocking`]
//! with the runtime still driving on another thread. Nothing here calls one of them directly from
//! an async context.
//!
//! A long operation runs under a [`CancellationToken`], and the only way this service learns its
//! caller has gone away is a **send failing into that request's dropped receiver** —
//! `tddy_rpc::RpcService` carries no cancellation surface at all (recorded in
//! `docs/dev/todo/2026-09-15-rpcservice-has-no-cancellation-surface.md`). So the progress sink
//! cancels the token on a failed send, and that is the disconnect signal.
//!
//! Operations that touch a root's tree or its `.restructure/` state take that root's queue first
//! (see [`WorkspaceIndex::hold`]), because two runs on one tree would interleave their edits. A
//! run's state is keyed by its plan, so what the queue protects is the tree, not the journal.

use std::path::{Path, PathBuf};
use std::time::Instant;

use tddy_code_restructuring::plan_store::OpStaleness;
use tddy_code_restructuring::runner::{self, Command, Options};
use tddy_code_restructuring::RestructureError;
use tddy_rpc::Status;
use tokio::sync::{mpsc, OwnedMutexGuard};
use tokio_stream::wrappers::ReceiverStream;
use tokio_util::sync::CancellationToken;

use crate::activity::Activity;
use crate::apply::{apply_plan, servers_for_a_run, HeldPlan};
use crate::index::WorkspaceIndex;
use crate::status::status_of;
use tddy_index_daemon_interface::proto::code_index::{
    restructure_event, ApplyRequest, CheckRequest, Finding, IndexProgress, RestructureEvent,
    WorkspacesResponse,
};
use tddy_index_daemon_interface::EventStream;

/// The sending half of one request's [`EventStream`].
pub(crate) type EventSender<T> = mpsc::Sender<Result<T, Status>>;

/// How many events one request may have in flight before its producer waits for the consumer.
///
/// Deep enough that a burst of per-operation events does not stall an apply, shallow enough that a
/// consumer which has stopped reading is noticed while the run still has work left to cancel.
const EVENT_CHANNEL_CAPACITY: usize = 64;

/// Which workspace roots this process currently holds an index for.
///
/// The one request that names no root, and the one logged at DEBUG rather than INFO: it reads
/// state, writes nothing and is what a dashboard polls, so a line per call at INFO would bury the
/// requests that did work. What it answers is on the record anyway — every root it reports arrived
/// in an INFO line of its own, and every root it stops reporting was logged as reaped.
pub(crate) async fn serve_workspaces(index: &WorkspaceIndex) -> WorkspacesResponse {
    let workspaces = index.warm_workspaces().await;
    log::debug!(
        target: "tddy_index_daemon::operations",
        "workspaces: answered with {} warm root(s)", workspaces.len()
    );
    WorkspacesResponse { workspaces }
}

/// Everything wrong with a plan, without writing anything.
pub(crate) async fn serve_check(
    index: &WorkspaceIndex,
    request: CheckRequest,
) -> Result<EventStream<RestructureEvent>, Status> {
    let (activity, root) = Activity::arrived("check", index, &request.workspace_root).await?;
    let plan = activity.refusing(plan_path(&root, &request.plan))?;
    let plan_file = plan.clone();
    let deep = request.deep;
    let budget = file_budget(request.file_budget);
    let (events, stream) = event_stream();
    let index = index.clone();

    tokio::spawn(async move {
        let Some(queued) = hold_saying_so(&index, &root, &events).await else {
            activity.cancelled();
            return;
        };
        // A shallow check is answered from the text alone, so it neither waits for an index nor
        // needs a server — which is what makes it worth having separately from an apply.
        let client = if deep {
            match index.client_for_turn(&root, &queued).await {
                Ok(client) => Some(client),
                Err(refusal) => {
                    activity.refused(&refusal);
                    let _ = events.send(Err(refusal)).await;
                    return;
                }
            }
        } else {
            None
        };

        let cancel = index.runs().cancellation();
        let options = Options {
            command: Command::Check,
            target: Some(plan),
            deep,
            budget,
            // A deep check waits for the index, and what it says while it waits belongs to the
            // caller who is waiting with it. The account carries what a check produces that is not
            // a finding — a cross-crate move's blast radius and the file-budget report — which is
            // prose about the run rather than a defect in the plan, and `note` is the field this
            // schema has for exactly that.
            progress: progress_into(events.clone(), cancel.clone()),
            account: note_into(events.clone(), cancel.clone()),
            // The same observer the language servers report to, so a check's `cargo`/`git` join
            // them in the one record the host named with `--spawn-record`.
            spawns: index.spawn_recorder(),
            wait_heartbeat: index.wait_heartbeat(),
            installed: index.supports(),
            ..Options::new(index.fs_arc(), index.git_program())
        };

        // A loaded plan is checked as the store holds it, which is the plan an apply would run; one
        // that is not loaded is read from its file, since a check does not load what it looks at.
        let held = match held_copy(&index, &root, &plan_file).await {
            Ok(held) => held,
            Err(refusal) => {
                activity.refused(&refusal);
                let _ = events.send(Err(refusal)).await;
                return;
            }
        };
        let checked = {
            let root = root.clone();
            let cancel = cancel.clone();
            tokio::task::spawn_blocking(move || match held {
                Some((plan, stale)) => {
                    // A stale operation is a finding too: the check says what an apply would refuse.
                    let stale = runner::stale_findings(&plan, &stale);
                    runner::check_plan(&root, plan, options, client, cancel).map(|mut found| {
                        found.extend(stale);
                        found
                    })
                }
                None => runner::check(&root, options, client, cancel),
            })
            .await
        };

        // A run whose caller went away ended because of that, whatever the engine returned: this
        // token is cancelled by nothing but a sink whose send found nobody listening, so it *is*
        // the disconnect. Reported here rather than as a refusal, and the refusal is not sent —
        // the receiver it would go to is the one that is gone.
        if cancel.is_cancelled() {
            activity.cancelled();
            return;
        }

        // Findings are results, not refusals: `runner::check` hands them back as values and this
        // is where they become the events the schema declares. A plan with findings is a check
        // that worked, so the stream ends with them rather than with an error.
        let Some(findings) = reported(&events, checked, &activity).await else {
            return;
        };
        log::debug!(
            target: "tddy_index_daemon::operations",
            "check: {} finding(s) to report", findings.len()
        );
        for finding in findings {
            if events.send(Ok(finding_event(&finding))).await.is_err() {
                activity.cancelled();
                return;
            }
        }
        activity.answered();
    });

    Ok(stream)
}

/// Execute a plan against the working tree, one event per operation.
pub(crate) async fn serve_apply(
    index: &WorkspaceIndex,
    request: ApplyRequest,
) -> Result<EventStream<RestructureEvent>, Status> {
    let (activity, root) = Activity::arrived("apply", index, &request.workspace_root).await?;
    let plan = activity.refusing(plan_path(&root, &request.plan))?;
    let options = Options {
        command: Command::Apply,
        target: Some(plan.clone()),
        dry_run: request.dry_run,
        resume: request.resume,
        from: request.from.map(|from| from as usize),
        stop_after: request.stop_after.map(|stop_after| stop_after as usize),
        // The same observer the language servers report to, so an apply's `git`/`cargo`/`rustfmt`
        // join them in the one record the host named with `--spawn-record`.
        spawns: index.spawn_recorder(),
        wait_heartbeat: index.wait_heartbeat(),
        ..Options::new(index.fs_arc(), index.git_program())
    };
    let (events, stream) = event_stream();
    let index = index.clone();

    tokio::spawn(async move {
        let Some(queued) = hold_saying_so(&index, &root, &events).await else {
            activity.cancelled();
            return;
        };
        // Loaded first, so a plan the store refuses — two operations sharing an id — is refused
        // before a language server is waited for.
        let held = match loaded_for_a_run(&index, &root, &plan).await {
            Ok(held) => held,
            Err(refusal) => {
                activity.refused(&refusal);
                let _ = events.send(Err(refusal)).await;
                return;
            }
        };
        let (client, options) =
            match servers_for_a_run(&index, &root, &queued, &held, options).await {
                Ok(served) => served,
                Err(refusal) => {
                    activity.refused(&refusal);
                    let _ = events.send(Err(refusal)).await;
                    return;
                }
            };

        let cancel = index.runs().cancellation();
        let progress = progress_into(events.clone(), cancel.clone());
        // The run's own sinks too, not only its index waits': a compile gate takes minutes, and what
        // it says meanwhile is both the caller's account of it and how the run learns they have gone.
        let options = Options {
            progress: progress.clone(),
            account: note_into(events.clone(), cancel.clone()),
            ..options
        };
        let applied = {
            let events = events.clone();
            let cancel = cancel.clone();
            let writing = index.runs().applying();
            tokio::task::spawn_blocking(move || {
                let _writing = writing;
                apply_plan(&root, &held, &options, client, cancel, progress, &events)
            })
            .await
        };
        // The same disconnect rule as a check: nobody is left to answer. When this process is what
        // stopped the run its caller is still there, and is told like any other whose run failed.
        if cancel.is_cancelled() && !index.runs().are_stopping() {
            // A tree that could not be put back is on the record whoever is listening.
            if let Ok(Err(failure @ RestructureError::NotRestored { .. })) = &applied {
                log::error!(target: "tddy_index_daemon::operations", "{failure}");
            }
            activity.cancelled();
            return;
        }
        if reported(&events, applied, &activity).await.is_some() {
            activity.answered();
        }
    });

    Ok(stream)
}

/// The plan an apply runs, loaded into its root's store if the store does not already hold it.
///
/// What makes `load` optional: an apply of a plan nobody loaded loads it and leaves it loaded, so
/// the plans a root holds are the plans it has run as well as the ones it was told to hold.
async fn loaded_for_a_run(
    index: &WorkspaceIndex,
    root: &Path,
    plan: &Path,
) -> Result<HeldPlan, Status> {
    let store = index.plans_of(root).await;
    let plan = plan.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut held = store.lock().expect("a root's plan store");
        held.load(std::slice::from_ref(&plan))?;
        let key = held.key_for(&plan)?;
        drop(held);
        Ok(HeldPlan { store, key })
    })
    .await
    .map_err(|failure| joined("load", &failure))?
    .map_err(|refusal: tddy_code_restructuring::RestructureError| status_of(&refusal))
}

/// The store's copy of `plan` and its stale operations, if its root has loaded it.
async fn held_copy(
    index: &WorkspaceIndex,
    root: &Path,
    plan: &Path,
) -> Result<Option<(tddy_code_restructuring::Plan, Vec<OpStaleness>)>, Status> {
    let store = index.plans_of(root).await;
    let plan = plan.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let held = store.lock().expect("a root's plan store");
        // A path that names no plan has no key, hence nothing held under it — and is refused where
        // the check reads the file.
        let key = held.key_for(&plan).ok()?;
        Some((held.get(&key)?.plan.clone(), held.stale_ops(&key)))
    })
    .await
    .map_err(|failure| joined("check", &failure))
}

/// Wait for `root`'s turn, saying so on the request's own stream every heartbeat — and dropping
/// out of the queue when a send fails, which is the only signal this host gets that the caller has
/// hung up.
///
/// The send is `events.send(..).await`, not the blocking one [`progress_into`] uses: this runs
/// on the async runtime, where `blocking_send` would panic. A caller who has gone is noticed within
/// one heartbeat, and the pending lock is dropped with the future — the gate is neither held nor
/// taken, so the next request on the root proceeds.
///
/// `None` is that hang-up. `Some(guard)` is this request's turn, which the caller holds for the
/// whole run.
async fn hold_saying_so(
    index: &WorkspaceIndex,
    root: &Path,
    events: &EventSender<RestructureEvent>,
) -> Option<OwnedMutexGuard<()>> {
    let mut queued = std::pin::pin!(index.hold(root));
    let mut beat = tokio::time::interval(index.wait_heartbeat());
    // `interval`'s first tick is immediate; a queue is announced a cadence in, not at once.
    beat.tick().await;
    let began = Instant::now();
    loop {
        tokio::select! {
            guard = &mut queued => return Some(guard),
            _ = beat.tick() => {
                let line = format!(
                    "still waiting ({}s) — queued behind another operation on `{}`",
                    began.elapsed().as_secs(),
                    root.display()
                );
                if events.send(Ok(indexing_event(&line))).await.is_err() {
                    return None;
                }
            }
        }
    }
}

/// One request's event channel and the stream its caller reads.
pub(crate) fn event_stream<T>() -> (EventSender<T>, EventStream<T>) {
    let (events, receiver) = mpsc::channel(EVENT_CHANNEL_CAPACITY);
    (events, ReceiverStream::new(receiver))
}

/// What an operation produced, having reported its refusal into its own stream if it had one.
///
/// A refusal is the last item in the stream; a stream that ends without one *is* the success
/// answer, since there is no terminal "it worked" event to invent beyond what the operation
/// returned and streamed.
async fn reported<T>(
    events: &EventSender<RestructureEvent>,
    outcome: Result<tddy_code_restructuring::Result<T>, tokio::task::JoinError>,
    activity: &Activity,
) -> Option<T> {
    let refusal = match outcome {
        Ok(Ok(produced)) => return Some(produced),
        Ok(Err(refusal)) => status_of(&refusal),
        Err(failure) => joined(activity.method(), &failure),
    };
    activity.refused(&refusal);
    let _ = events.send(Err(refusal)).await;
    None
}

/// A progress sink that streams each line to the caller who asked for the work, and cancels that
/// work when the caller is no longer there to hear it.
///
/// Sent by [`say_to_caller`], whose failed send is the one disconnect signal a handler gets.
pub(crate) fn progress_into(
    events: EventSender<RestructureEvent>,
    cancel: CancellationToken,
) -> tddy_code_restructuring::backends::rust::ProgressSink {
    std::sync::Arc::new(move |line: &str| {
        say_to_caller(&events, &cancel, indexing_event(line));
    })
}

/// Send one event of a run to its caller, cancelling the run when nobody is there to hear it.
///
/// Waits while the caller's buffer is full rather than dropping the event: every caller of this is
/// the synchronous restructuring engine inside [`tokio::task::spawn_blocking`], so blocking this
/// thread is exactly the backpressure that keeps a fast producer from outrunning a slow consumer. A
/// run that has been cancelled waits for nobody: what it has left to do is put its files back, and a
/// caller that stopped reading must not hold that up.
pub(crate) fn say_to_caller(
    events: &EventSender<RestructureEvent>,
    cancel: &CancellationToken,
    event: RestructureEvent,
) {
    if cancel.is_cancelled() {
        // Full or closed are the same here: the line is lost, and the run ends either way.
        let _ = events.try_send(Ok(event));
        return;
    }
    let heard = tokio::runtime::Handle::current().block_on(async {
        tokio::select! {
            biased;
            sent = events.send(Ok(event)) => sent.is_ok(),
            () = cancel.cancelled() => true,
        }
    });
    if !heard {
        log::debug!(
            target: "tddy_index_daemon::operations",
            "nobody is listening to this run any more; cancelling it"
        );
        cancel.cancel();
    }
}

/// A sink that streams each line as a note to the caller who asked for the work, cancelling that
/// work when the caller is no longer there to hear it.
///
/// The same send-and-cancel discipline as [`progress_into`], and a different event because the two
/// lines are different claims: one is the language server saying how far it has got, and a note is
/// the run itself saying something about an operation that is not a finding.
pub(crate) fn note_into(
    events: EventSender<RestructureEvent>,
    cancel: CancellationToken,
) -> tddy_code_restructuring::backends::rust::ProgressSink {
    std::sync::Arc::new(move |line: &str| {
        say_to_caller(&events, &cancel, note_event(line));
    })
}

/// One thing a check found, attributed to the operation that caused it.
pub(crate) fn finding_event(
    finding: &tddy_code_restructuring::runner::Finding,
) -> RestructureEvent {
    RestructureEvent {
        event: Some(restructure_event::Event::Finding(Finding {
            operation: finding.operation as u32,
            detail: finding.detail.clone(),
        })),
    }
}

/// One line the run has to say about itself that is neither progress nor a finding.
pub(crate) fn note_event(line: &str) -> RestructureEvent {
    RestructureEvent {
        event: Some(restructure_event::Event::Note(line.to_string())),
    }
}

/// One line of index progress, as the event a stream carries it in.
pub(crate) fn indexing_event(line: &str) -> RestructureEvent {
    RestructureEvent {
        event: Some(restructure_event::Event::Indexing(IndexProgress {
            line: line.to_string(),
            ..IndexProgress::default()
        })),
    }
}

/// The plan a request names: absolute as given, or relative to the root it named, as the schema
/// states. Never relative to this process's own directory — it serves several trees.
pub(crate) fn plan_path(root: &Path, plan: &str) -> Result<PathBuf, Status> {
    if plan.trim().is_empty() {
        return Err(Status::invalid_argument("the request names no plan"));
    }
    let named = Path::new(plan);
    let resolved = if named.is_absolute() {
        named.to_path_buf()
    } else {
        root.join(named)
    };
    // Refused here, naming the path, rather than left to surface as an `Io` error from the read
    // several frames down — which maps to `Internal`, i.e. "the caller neither caused this nor can
    // fix it". A plan the caller named and that is not there is the opposite of that. Same class as
    // an unreachable workspace root, and refused the same way.
    if !resolved.is_file() {
        return Err(Status::failed_precondition(format!(
            "no plan at `{}`",
            resolved.display()
        )));
    }
    Ok(resolved)
}

/// The file-length budget a request asked for, if it asked for one.
///
/// Zero is "no budget report": proto3 cannot tell an unset `uint32` from a zero one, and a budget
/// of zero lines would report every file the plan names as over it.
fn file_budget(lines: u32) -> Option<usize> {
    (lines > 0).then_some(lines as usize)
}

/// A blocking operation that did not finish because its thread came apart — a defect in this host,
/// never in the request.
pub(crate) fn joined(operation: &str, failure: &tokio::task::JoinError) -> Status {
    Status::internal(format!("the {operation} task did not complete: {failure}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;

    /// The production configuration, not an approximation of it: a runtime is driving, and the
    /// sink is called from the blocking thread the synchronous engine runs on.
    #[tokio::test(flavor = "multi_thread")]
    async fn streams_a_progress_line_from_the_blocking_thread_the_engine_runs_on() {
        // Given a sink into one request's stream
        let (events, mut stream) = event_stream();
        let cancel = CancellationToken::new();
        let sink = progress_into(events, cancel.clone());

        // When the engine reports a line from inside its blocking work
        tokio::task::spawn_blocking(move || sink("loading crate graph 12%"))
            .await
            .expect("the blocking work completes");

        // Then the caller who asked for the work hears it, and the work carries on
        assert_eq!(
            stream
                .next()
                .await
                .expect("a streamed event")
                .map_err(|status| status.to_string()),
            Ok(indexing_event("loading crate graph 12%"))
        );
        assert!(
            !cancel.is_cancelled(),
            "a heard line must not stop the work"
        );
    }

    /// The only disconnect signal a handler gets: `tddy_rpc::RpcService` has no cancellation
    /// surface, so a send into a dropped receiver is what says the caller has gone.
    #[tokio::test(flavor = "multi_thread")]
    async fn cancels_the_work_when_nobody_is_left_to_hear_its_progress() {
        // Given a sink whose caller has stopped listening
        let (events, stream) = event_stream::<RestructureEvent>();
        let cancel = CancellationToken::new();
        let sink = progress_into(events, cancel.clone());
        drop(stream);

        // When the engine reports a line from inside its blocking work
        tokio::task::spawn_blocking(move || sink("loading crate graph 12%"))
            .await
            .expect("the blocking work completes");

        // Then the work is cancelled rather than run to completion for nobody
        assert!(
            cancel.is_cancelled(),
            "a run nobody is waiting for must be cancelled"
        );
    }

    #[test]
    fn reads_a_plan_named_relatively_against_the_root_it_came_with() {
        // Given a plan that exists, named relative to its workspace root
        let tree = tempfile::tempdir().expect("a temporary tree");
        std::fs::create_dir_all(tree.path().join("plans")).expect("the plans directory");
        std::fs::write(tree.path().join("plans/carve.jsonl"), "").expect("the plan");

        // When it is resolved
        let plan = plan_path(tree.path(), "plans/carve.jsonl").expect("a relative plan resolves");

        // Then it is resolved against that root, not against this process's directory
        assert_eq!(plan, tree.path().join("plans/carve.jsonl"));
    }

    #[test]
    fn keeps_a_plan_named_absolutely_as_it_was_given() {
        // Given a plan that exists somewhere other than under the root the request named
        let elsewhere = tempfile::tempdir().expect("a temporary directory");
        let named = elsewhere.path().join("carve.jsonl");
        std::fs::write(&named, "").expect("the plan");
        let root = Path::new("/trees/one");

        // When it is resolved
        let plan = plan_path(root, &named.to_string_lossy()).expect("an absolute plan resolves");

        // Then the root is not prepended to it
        assert_eq!(plan, named);
    }

    #[test]
    fn refuses_a_plan_that_is_not_there_rather_than_resolving_a_path_nothing_can_read() {
        // Given a reachable tree and a plan name nothing under it answers to
        let tree = tempfile::tempdir().expect("a temporary tree");

        // When it is resolved
        let refusal =
            plan_path(tree.path(), "absent.jsonl").expect_err("a missing plan is refused");

        // Then the refusal says the tree is wrong and names what was not found, rather than
        // deferring to an `Io` error several frames down that would read as this host's fault
        assert_eq!(refusal.code(), tddy_rpc::Code::FailedPrecondition);
        assert!(
            refusal.message().contains("absent.jsonl"),
            "the refusal must name the plan, was: {}",
            refusal.message()
        );
    }

    #[test]
    fn reads_a_zero_file_budget_as_no_budget_report_at_all() {
        // Given the budget a request that asked for none carries
        // When it is read
        // Then no report is asked for, rather than one that flags every file
        assert_eq!(file_budget(0), None);
        assert_eq!(file_budget(500), Some(500));
    }
}
