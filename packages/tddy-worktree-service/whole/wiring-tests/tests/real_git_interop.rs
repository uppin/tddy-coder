//! The real-git interop set of `tddy-worktree-service` (`#bazel-rust-2` 16/19): a real `git` client,
//! driving the real `tddy-remote-git-repo` binary as its `GIT_SSH_COMMAND`, over a real LiveKit
//! server, against the real `remote_git.RemoteGitService` spawning a real `git upload-pack` /
//! `git receive-pack`. Only a genuine git on both ends verifies that the pack negotiation survives
//! the relay and its frame chunking byte for byte — the binary-safe clone, `fsck --strict`, the
//! multi-round fetch negotiation and the push are that proof. Everything else about the service
//! (admission, project resolution, the shim's argv and credentials, stderr and exit propagation) is
//! tested in `remote_git_livekit_acceptance.rs` with no git at either end.
//!
//! Non-hermetic: needs the host `git`, a LiveKit server (`LIVEKIT_TESTKIT_WS_URL`, or Docker) and a
//! built `tddy-remote-git-repo`. `tddy_workspace_bins::git_stub::REAL_GIT_INTEROP_TESTS` lists these
//! tests, and the marker guard in `tddy-testing-commons` holds the list to these call sites.
//!
//! PRD: docs/ft/daemon/remote-git-repo.md § End to end (AC5, AC6, AC20–AC23).

#[allow(dead_code)]
mod remote_git_livekit_support;

mod in_memory_projects;

use pretty_assertions::assert_eq;
use remote_git_livekit_support::*;
use serial_test::serial;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_binary_content_without_corrupting_a_single_byte() {
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "clones_binary_content_without_corrupting_a_single_byte",
    );
    // Given a repository whose contents include every byte value
    let project = a_served_project("binary").await;
    let expected = std::fs::read(project.repo_path.join("payload.bin")).expect("read origin blob");

    // When
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-binary"],
    );

    // Then the working copy is byte-identical — the assertion a PTY transport cannot pass
    let cloned = std::fs::read(project.workspace.join("clone-binary").join("payload.bin"))
        .expect("read cloned blob");
    assert_eq!(cloned.len(), expected.len());
    assert_eq!(cloned, expected);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn passes_gits_own_integrity_check_on_the_cloned_object_database() {
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "passes_gits_own_integrity_check_on_the_cloned_object_database",
    );
    // Given a fresh clone
    let project = a_served_project("fsck").await;
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-fsck"],
    );

    // When git verifies every object it received
    let clone = project.workspace.join("clone-fsck");
    let output = git(&project, &clone, &["fsck", "--strict"]);

    // Then
    assert!(
        output.status.success(),
        "git fsck reported a damaged object database:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn fetches_a_commit_that_landed_upstream_after_the_clone() {
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "fetches_a_commit_that_landed_upstream_after_the_clone",
    );
    // Given a clone taken before an upstream commit
    let project = a_served_project("fetch").await;
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-fetch"],
    );
    let clone = project.workspace.join("clone-fetch");
    std::fs::write(project.repo_path.join("NEW.md"), "landed later\n").expect("write NEW.md");
    local_git(&project.repo_path, &["add", "."]);
    local_git(&project.repo_path, &["commit", "-m", "later"]);
    let upstream_head = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    git_ok(&project, &clone, &["fetch", "origin"]);

    // Then
    assert_eq!(
        local_git(&clone, &["rev-parse", "origin/main"]),
        upstream_head
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn pushes_a_new_branch_into_the_daemon_side_repository() {
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "pushes_a_new_branch_into_the_daemon_side_repository",
    );
    // Given a clone with a commit on a new branch
    let project = a_served_project("push").await;
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-push"],
    );
    let clone = project.workspace.join("clone-push");
    local_git(&clone, &["checkout", "-b", "feat/from-the-clone"]);
    std::fs::write(clone.join("FEATURE.md"), "pushed\n").expect("write FEATURE.md");
    local_git(&clone, &["add", "."]);
    local_git(&clone, &["commit", "-m", "feature"]);
    let pushed_head = local_git(&clone, &["rev-parse", "HEAD"]);

    // When
    git_ok(&project, &clone, &["push", "origin", "feat/from-the-clone"]);

    // Then the branch exists on the daemon side at the pushed commit
    assert_eq!(
        local_git(
            &project.repo_path,
            &["rev-parse", "refs/heads/feat/from-the-clone"]
        ),
        pushed_head
    );
}

/// Payload the throughput probe pushes through the data channel. Overridable so the same probe can
/// be pointed at a repository large enough to expose a ceiling a smaller one would hide.
fn throughput_payload_bytes() -> usize {
    std::env::var("TDDY_REMOTE_GIT_THROUGHPUT_BYTES")
        .ok()
        .and_then(|raw| raw.parse().ok())
        .unwrap_or(64 * 1024 * 1024)
}

/// Incompressible content, so the measurement reflects bytes actually carried rather than how well
/// zlib folded a repeating pattern away.
fn incompressible_bytes(len: usize) -> Vec<u8> {
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 24) as u8
        })
        .collect()
}

/// How fast a clone actually moves over the LiveKit data channel.
///
/// `#[ignore]` on purpose, for two reasons that would otherwise make it a bad default-suite test:
/// it seeds and transfers tens of megabytes, far outside the suite's time budget, and the rate is
/// hardware- and network-dependent, so any threshold would be a flake generator rather than a
/// guarantee. What it asserts is correctness at size — every byte arrives intact — and what it
/// *reports* is the rate, so the ceiling can be re-measured on demand instead of guessed at.
///
/// Run: `LIVEKIT_TESTKIT_WS_URL=<url> scripts/bazel-run.sh test --config=livekit
/// //packages/tddy-worktree-service/whole/wiring-tests:nonhermetic-test-real_git_interop --test_arg=--ignored`
/// Size: `TDDY_REMOTE_GIT_THROUGHPUT_BYTES=157286400` for 150 MiB.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
#[ignore = "throughput probe: seeds and transfers tens of MB on demand"]
async fn clones_a_large_repository_with_every_byte_intact() {
    let _real_git = tddy_workspace_bins::git_stub::real_git_interop(
        "clones_a_large_repository_with_every_byte_intact",
    );
    // Given a served project carrying a payload big enough to need many thousands of frames
    let project = a_served_project("throughput").await;
    let payload = incompressible_bytes(throughput_payload_bytes());
    std::fs::write(project.repo_path.join("large.bin"), &payload).expect("write large payload");
    local_git(&project.repo_path, &["add", "."]);
    local_git(&project.repo_path, &["commit", "-m", "large payload"]);

    // When it is cloned through the real binary over the real data channel
    let started = std::time::Instant::now();
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-large"],
    );
    let elapsed = started.elapsed();

    // Then every byte survived the round trip
    let cloned = std::fs::read(project.workspace.join("clone-large").join("large.bin"))
        .expect("read cloned payload");
    assert_eq!(cloned.len(), payload.len());
    assert_eq!(cloned, payload);

    let megabytes = payload.len() as f64 / (1024.0 * 1024.0);
    println!(
        "throughput: {:.1} MiB cloned in {:.1}s = {:.2} MiB/s",
        megabytes,
        elapsed.as_secs_f64(),
        megabytes / elapsed.as_secs_f64()
    );
}
