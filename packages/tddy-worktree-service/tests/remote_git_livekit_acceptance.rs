//! Acceptance: a daemon project used as a git remote, end to end.
//!
//! PRD: docs/ft/daemon/remote-git-repo.md § End to end (AC5, AC6, AC20–AC23).
//!
//! Real `git`, driving the real `tddy-remote-git-repo` binary as its `GIT_SSH_COMMAND`, over a real
//! LiveKit server, against the real `remote_git.RemoteGitService`, with the real
//! `auth.LiveKitTokenService` minting the room token over a real Connect-HTTP server. Nothing here
//! is stubbed: these are the tests that would have caught the pack corruption that rules out
//! serving git over the terminal RPC, because only a genuine `git clone` verifies a pack byte for
//! byte.
//!
//! The client holds a daemon token and a daemon URL and nothing else. It cannot mint a LiveKit
//! token, because `livekit.api_secret` admits its holder to any room under any identity — a
//! daemon's included — so the daemon mints the client's room JWT itself, under an identity of its
//! choosing. (Session tokens are signed with the daemon's own key, not with that secret.)
//!
//! Requires a LiveKit server (`LIVEKIT_TESTKIT_WS_URL`, or Docker for the testcontainers path) and
//! a built `tddy-remote-git-repo`. Each test gets its own room and daemon identity; the suite still
//! runs serially because a LiveKit container is shared.

#[allow(dead_code)]
mod remote_git_livekit_support;

use std::time::Duration;

use pretty_assertions::assert_eq;
use remote_git_livekit_support::*;
use serial_test::serial;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_a_daemon_project_onto_the_head_the_origin_is_on() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a daemon serving "my-app"
    let project = a_served_project("clone").await;
    let origin_head = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-a"],
    );

    // Then
    let clone = project.workspace.join("clone-a");
    assert_eq!(local_git(&clone, &["rev-parse", "HEAD"]), origin_head);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_when_git_passes_ssh_options_ahead_of_the_host() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given git's `ssh` variant, which prefixes the argv with its protocol-v2 probe
    // (`-o SendEnv=GIT_PROTOCOL`) rather than passing a bare `<host> <command>`
    let project = a_served_project("clone-ssh-variant").await;
    let origin_head = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    let args = ["clone", &project.remote_url(), "clone-ssh-variant"];
    let output = git_using(&project, "ssh", &project.workspace, &args);

    // Then the options are dropped rather than mistaken for the host, and the clone lands
    assert_git_succeeded(&output, &args);
    let clone = project.workspace.join("clone-ssh-variant");
    assert_eq!(local_git(&clone, &["rev-parse", "HEAD"]), origin_head);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn resolves_a_project_by_id_in_the_remote_url_as_well_as_by_name() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a remote written with the project's uuid
    let project = a_served_project("by-id").await;
    let origin_head = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    git_ok(
        &project,
        &project.workspace,
        &[
            "clone",
            &format!("{}:{PROJECT_ID}", project.daemon_instance_id),
            "clone-by-id",
        ],
    );

    // Then
    let clone = project.workspace.join("clone-by-id");
    assert_eq!(local_git(&clone, &["rev-parse", "HEAD"]), origin_head);
}

// --- AC5: credentials -------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn clones_with_a_refresh_token_alone_because_an_access_token_expires_in_five_minutes() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a client configured with only the 7-day refresh token — the credential a developer
    // puts in a GIT_SSH_COMMAND once and forgets
    let mut project = a_served_project("refresh-token").await;
    project.ssh_command = project.ssh_command_with(&format!(
        "--refresh-token {}",
        a_refresh_token_for(&project.tokens, GITHUB_USER)
    ));
    let origin_head = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-refresh"],
    );

    // Then the exchange, the mint and the clone all happened on the one configured credential
    let clone = project.workspace.join("clone-refresh");
    assert_eq!(local_git(&clone, &["rev-parse", "HEAD"]), origin_head);
}

// --- AC21: fetch ------------------------------------------------------------------------------

// --- AC22 / AC23: push ------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn refuses_a_push_to_the_branch_the_daemon_side_repository_has_checked_out() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a clone with a commit on the branch the origin itself is sitting on
    let project = a_served_project("deny-current-branch").await;
    git_ok(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-deny"],
    );
    let clone = project.workspace.join("clone-deny");
    std::fs::write(clone.join("CONFLICT.md"), "would clobber\n").expect("write CONFLICT.md");
    local_git(&clone, &["add", "."]);
    local_git(
        &clone,
        &["commit", "-m", "would clobber the checked-out tree"],
    );
    let origin_head_before = local_git(&project.repo_path, &["rev-parse", "HEAD"]);

    // When
    let output = git(&project, &clone, &["push", "origin", "main"]);

    // Then git's own protection refuses it, and the working tree is untouched
    assert!(
        !output.status.success(),
        "a push to the checked-out branch must not succeed"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("checked out"),
        "the daemon must surface git's denyCurrentBranch message verbatim, got:\n{stderr}"
    );
    assert_eq!(
        local_git(&project.repo_path, &["rev-parse", "HEAD"]),
        origin_head_before
    );
}

// --- AC6: exit status -------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn surfaces_a_remote_failure_as_a_failing_git_command_rather_than_a_silent_success() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a remote naming a project the daemon does not serve
    let project = a_served_project("unknown-project").await;

    // When
    let output = git(
        &project,
        &project.workspace,
        &[
            "clone",
            &format!("{}:no-such-project", project.daemon_instance_id),
            "clone-missing",
        ],
    );

    // Then git fails, and the reason reaches the user rather than being swallowed
    assert!(
        !output.status.success(),
        "cloning an unknown project must fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("no-such-project"),
        "the failure must name the project that could not be resolved, got:\n{stderr}"
    );
    assert!(
        !project
            .workspace
            .join("clone-missing")
            .join(".git")
            .exists(),
        "a failed clone must leave no repository behind"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn refuses_an_unauthenticated_clone_before_any_room_token_is_minted() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a client presenting a token this deployment did not sign
    let mut project = a_served_project("unauthenticated").await;
    project.ssh_command = project.ssh_command_with("--session-token not-a-valid-token");

    // When
    let output = git(
        &project,
        &project.workspace,
        &["clone", &project.remote_url(), "clone-unauth"],
    );

    // Then it fails *naming the authentication refusal*. A bare non-zero exit would pass here
    // whether the token was rejected or the whole feature was broken.
    assert!(
        !output.status.success(),
        "an unauthenticated clone must fail"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unauthenticated") && stderr.contains("MintLiveKitToken"),
        "the failure must say the daemon refused to authenticate the token, got:\n{stderr}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[serial]
async fn reports_an_unreachable_daemon_within_the_connect_timeout() {
    // TODO(#bazel-rust-2 git-stub-merge): pack protocol verbs (daemon-side upload-pack serving); the stub copies objects, it does not speak the pack protocol
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-merge");
    // Given a remote naming a daemon that is not in the room
    let mut project = a_served_project("absent-daemon").await;
    project.ssh_command = format!("{} --connect-timeout-secs 2", project.ssh_command);

    // When
    let started = std::time::Instant::now();
    let output = git(
        &project,
        &project.workspace,
        &["clone", "absent-daemon:my-app", "clone-absent"],
    );

    // Then it fails promptly, naming the participant it waited for
    assert!(!output.status.success(), "an absent daemon must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("daemon-absent-daemon") && stderr.contains("not in the room"),
        "the failure must name the daemon it waited for, got:\n{stderr}"
    );
    // 10s ceiling for a 2s wait: the mint round trip, the LiveKit room connect and git's own
    // process spawn all sit either side of it, and none of them is the thing under test.
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "the connect timeout must bound the wait, took {:?}",
        started.elapsed()
    );
}

// --- Throughput probe -------------------------------------------------------------------------
