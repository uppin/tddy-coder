//! The work queue's fetches are bounded (`#deaf-peer` 5/5).
//!
//! 2026-12-19, 22 `git fetch origin --prune --quiet` processes from the queue's commit-flow reads
//! hung for hours on a locked SSH key. The queue now runs its fetches through `tddy-git`'s bounded
//! remote-git runner (#deaf-peer 1/5). A remote that never answers is a `remote.origin.uploadpack`
//! script blocked on a FIFO the fixture releases on drop (see `queue_fetch_fixture`). No test sleeps.
//! That the queue's ssh runs in batch mode is `queue_fetch_batch_mode`'s: it needs no short bound, and
//! under one a slow spawn on a starved host would kill its fetch before the stub ran.

mod queue_fetch_fixture;

use std::sync::mpsc;
use std::time::{Duration, Instant};

use queue_fetch_fixture::AQueueClone;
use tddy_work_queue::commit_flow::CommitFlow;
use tddy_work_queue::git_ops::fetch_ref;

/// The bound every test in this binary runs remote git under (process-wide, set once).
const THE_BOUND: Duration = Duration::from_secs(2);
/// Far past the bound: a fetch still running here was never bounded.
const AN_UNBOUNDED_FETCH: Duration = Duration::from_secs(30);

fn with_the_bound() {
    tddy_git::set_git_network_timeout(THE_BOUND);
}

/// Run `fetch` on a thread of its own and wait at most [`AN_UNBOUNDED_FETCH`] for it.
fn a_fetch_that_must_end<T: Send + 'static>(
    fetch: impl FnOnce() -> T + Send + 'static,
) -> (T, Duration) {
    let started = Instant::now();
    let (done, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(fetch());
    });
    let outcome = ended
        .recv_timeout(AN_UNBOUNDED_FETCH)
        .expect("the fetch is still running: nothing bounded it");
    (outcome, started.elapsed())
}

#[test]
fn a_commit_flow_fetch_from_a_remote_that_never_answers_fails_at_the_bound() {
    // Given a queue clone whose origin never answers, under the bound
    with_the_bound();
    let repo = AQueueClone::whose_origin_never_answers();
    let clone = repo.clone.clone();

    // When the commit flow fetches
    let (fetched, took) = a_fetch_that_must_end(move || {
        CommitFlow::new(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            clone,
        )
        .fetch()
    });

    // Then it fails at the bound, saying the fetch was killed for not answering
    let refusal = fetched.expect_err("a fetch nobody answers must fail").0;
    assert!(
        refusal.contains(&format!("no answer within {} s", THE_BOUND.as_secs()))
            && refusal.contains("killed"),
        "{refusal}"
    );
    assert!(
        took >= THE_BOUND,
        "it waited the bound out first ({took:?})"
    );
}

#[test]
fn a_single_ref_fetch_from_a_remote_that_never_answers_fails_at_the_bound() {
    // Given a queue clone whose origin never answers, under the bound
    with_the_bound();
    let repo = AQueueClone::whose_origin_never_answers();
    let clone = repo.clone.clone();

    // When one branch is fetched for a pull or rebase
    let (fetched, _) = a_fetch_that_must_end(move || {
        fetch_ref(
            &tddy_workspace_bins::git_stub::git_program(),
            &tddy_git::GitCli,
            &clone,
            "origin",
            "feat/one",
        )
    });

    // Then it fails at the bound
    let refusal = format!("{}", fetched.expect_err("a fetch nobody answers must fail"));
    assert!(
        refusal.contains(&format!("no answer within {} s", THE_BOUND.as_secs())),
        "{refusal}"
    );
}
