//! The work queue's fetches cannot prompt (`#deaf-peer` 5/5): they run ssh in batch mode.
//!
//! The origin is a `remote.origin.uploadpack` script that writes the `GIT_SSH_COMMAND` it was started
//! with and refuses. No bound is set — the default applies and the script exits at once — so nothing
//! here is timed: a spawn that is slow on a starved host only makes the test slow, never wrong.

mod queue_fetch_fixture;

use std::fs;

use queue_fetch_fixture::AQueueClone;
use tddy_work_queue::commit_flow::CommitFlow;

#[test]
fn queue_fetches_run_ssh_in_batch_mode() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a queue clone whose origin reports the ssh command it was started with
    let (repo, report) = AQueueClone::whose_origin_reports_its_ssh_command();

    // When the commit flow fetches
    let fetched = CommitFlow::new(repo.clone.clone()).fetch();

    // Then ssh would have run in batch mode, unable to prompt
    let ssh = fs::read_to_string(&report).unwrap_or_else(|e| {
        panic!("the upload-pack ran and reported: {e}; the fetch ended with {fetched:?}")
    });
    assert!(
        ssh.contains("-o BatchMode=yes"),
        "GIT_SSH_COMMAND was {ssh:?}"
    );
}
