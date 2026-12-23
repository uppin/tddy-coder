//! Acceptance: `ListSessions` with `include_peers` and `include_starts` lists the starts running on the
//! other connected daemons beside their sessions, each naming its host (`#start-tab` 6/8) — and only
//! while that host answers.
//!
//! Two daemons, `host-a` and `host-b`, run in this process and reach each other through the
//! in-memory peer forwarder the cross-host suites share. A start is held on `host-b` by its project
//! repository's `post-checkout` hook, which waits until the test releases it (or the world is
//! dropped), so it is still running whenever host-a lists.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-20-start-peer-starts.md

mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::{Stream, StreamExt};
use pretty_assertions::assert_eq;
use support::{
    a_host, a_host_serving_another_user, Host, InProcessPeers, ANOTHER_USERS_TOKEN, HOST_A, HOST_B,
    THIS_PROJECT,
};
use tddy_rpc::{Request, Status};
use tddy_service::proto::session::start_session_event::Event as StartEvent;
use tddy_service::proto::session::{
    ListSessionsRequest, ListSessionsResponse, SessionService as _, SessionStartState,
    StartSessionEvent, StartSessionRequest,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const AN_EVENT_IS_DUE_WITHIN: Duration = Duration::from_secs(30);

type StartStream = Pin<Box<dyn Stream<Item = Result<StartSessionEvent, Status>> + Send>>;

struct World {
    peers: Arc<InProcessPeers>,
    a: Host,
    b: Host,
    /// The release file the held checkouts wait for; its directory goes with the world.
    release: PathBuf,
    _release_dir: tempfile::TempDir,
}

/// Every checkout in `repo` waits until `release` exists — or until the directory holding it is gone,
/// so a test that ends while a start is held does not leave its git child waiting.
fn hold_checkouts_until(repo: &Path, release: &Path) {
    let hook = repo.join(".git/hooks/post-checkout");
    let release_dir = release.parent().expect("the release file has a directory");
    std::fs::write(
        &hook,
        format!(
            "#!/bin/sh\nwhile [ -d '{}' ] && [ ! -f '{}' ]; do sleep 0.1; done\n",
            release_dir.display(),
            release.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn project_repo_of(host: &Host) -> PathBuf {
    let project = tddy_projects::project_storage::find_project(
        &host.sessions.path().join("projects"),
        THIS_PROJECT,
    )
    .unwrap()
    .expect("the project is registered");
    PathBuf::from(project.main_repo_path)
}

/// host-a and host-b, whose project checkouts on host-b are held until released.
fn a_world_holding_host_bs_checkouts() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host(HOST_A, &peers);
    let b = a_host_serving_another_user(HOST_B, &peers);
    let release_dir = tempfile::tempdir().unwrap();
    let release = release_dir.path().join("release");
    hold_checkouts_until(&project_repo_of(&b), &release);
    World {
        peers,
        a,
        b,
        release,
        _release_dir: release_dir,
    }
}

impl World {
    /// A workspace start on host-b, once it has named its task: held at its worktree cut.
    async fn a_start_held_on_host_b(&self) -> (StartStream, String) {
        self.a_start_held_on_host_b_for(TEST_TOKEN, "feat/peer-start")
            .await
    }

    /// [`Self::a_start_held_on_host_b`], started by `token`'s user on a branch named `branch`.
    async fn a_start_held_on_host_b_for(&self, token: &str, branch: &str) -> (StartStream, String) {
        let mut stream: StartStream = Box::pin(
            self.b
                .daemon
                .stream_start_session(Request::direct(StartSessionRequest {
                    session_token: token.to_string(),
                    project_id: THIS_PROJECT.to_string(),
                    session_type: "workspace".to_string(),
                    branch_worktree_intent: "new_branch_from_base".to_string(),
                    new_branch_name: branch.to_string(),
                    ..Default::default()
                }))
                .await
                .expect("host-b accepts the start")
                .into_inner(),
        );
        let first = tokio::time::timeout(AN_EVENT_IS_DUE_WITHIN, stream.next())
            .await
            .expect("the start names its task in time")
            .expect("a first event")
            .expect("not an error");
        match first.event {
            Some(StartEvent::Started(started)) => (stream, started.task_id),
            other => panic!("the first event names the task: {other:?}"),
        }
    }

    async fn host_a_lists(&self, include_starts: bool) -> ListSessionsResponse {
        self.a
            .daemon
            .list_sessions(Request::direct(ListSessionsRequest {
                session_token: TEST_TOKEN.to_string(),
                include_peers: true,
                include_starts,
            }))
            .await
            .expect("ListSessions is served")
            .into_inner()
    }

    fn release_checkouts(&self) {
        std::fs::write(&self.release, "").unwrap();
    }
}

/// `(task, host, state)` of each start `listed` holds, sorted.
fn starts_of(listed: &ListSessionsResponse) -> Vec<(String, String, i32)> {
    let mut starts: Vec<(String, String, i32)> = listed
        .starts
        .iter()
        .map(|s| (s.task_id.clone(), s.daemon_instance_id.clone(), s.state))
        .collect();
    starts.sort();
    starts
}

fn unreachable_of(listed: &ListSessionsResponse) -> Vec<&str> {
    let mut hosts: Vec<&str> = listed
        .unreachable_hosts
        .iter()
        .map(|h| h.daemon_instance_id.as_str())
        .collect();
    hosts.sort_unstable();
    hosts
}

fn running_on_host_b(task_id: &str) -> (String, String, i32) {
    (
        task_id.to_string(),
        HOST_B.to_string(),
        SessionStartState::SessionStartRunning as i32,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_start_running_on_another_host_is_listed_with_that_host() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a start held at its worktree cut on host-b
    let world = a_world_holding_host_bs_checkouts();
    let (_stream, task_id) = world.a_start_held_on_host_b().await;

    // When host-a lists every connected host's sessions and starts
    let listed = world.host_a_lists(true).await;

    // Then host-b's start is listed, running, naming host-b
    assert_eq!(starts_of(&listed), vec![running_on_host_b(&task_id)]);
    world.release_checkouts();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peers_start_is_not_asked_for_without_include_starts() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a start held at its worktree cut on host-b, which host-a lists when asked for starts
    let world = a_world_holding_host_bs_checkouts();
    let (_stream, task_id) = world.a_start_held_on_host_b().await;
    assert_eq!(
        starts_of(&world.host_a_lists(true).await),
        vec![running_on_host_b(&task_id)],
        "host-a lists host-b's start when asked for starts"
    );

    // When host-a lists every connected host's sessions without starts
    let listed = world.host_a_lists(false).await;

    // Then no start is listed
    assert_eq!(starts_of(&listed), Vec::new());
    world.release_checkouts();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peers_start_is_not_listed_while_the_peer_is_unreachable_and_the_peer_is_named() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a start held on host-b, which host-a lists while host-b answers
    let world = a_world_holding_host_bs_checkouts();
    let (_stream, task_id) = world.a_start_held_on_host_b().await;
    assert_eq!(
        starts_of(&world.host_a_lists(true).await),
        vec![running_on_host_b(&task_id)],
        "host-a lists host-b's start while host-b answers"
    );

    // When the link to host-b goes down and host-a lists again
    world.peers.cut_link(HOST_B);
    let listed = world.host_a_lists(true).await;

    // Then host-b's start is not listed, and host-b is named unreachable beside host-c
    assert_eq!(starts_of(&listed), Vec::new());
    assert_eq!(unreachable_of(&listed), vec![HOST_B, support::SILENT_HOST]);
    world.release_checkouts();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_users_start_on_a_peer_is_not_listed() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given two starts held on host-b: the operator's, and another OS user's
    let world = a_world_holding_host_bs_checkouts();
    let (_mine, my_task) = world.a_start_held_on_host_b().await;
    let (_theirs, _their_task) = world
        .a_start_held_on_host_b_for(ANOTHER_USERS_TOKEN, "feat/their-start")
        .await;

    // When the operator lists every connected host's sessions and starts from host-a
    let listed = world.host_a_lists(true).await;

    // Then only the operator's own start on host-b is listed — host-b was asked as the operator
    assert_eq!(starts_of(&listed), vec![running_on_host_b(&my_task)]);
    world.release_checkouts();
}
