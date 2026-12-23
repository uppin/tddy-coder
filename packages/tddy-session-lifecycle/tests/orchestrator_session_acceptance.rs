//! Acceptance: a person starts any number of **orchestrator** sessions with `StartSession`
//! (`session_role: "orchestrator"`), and the daemon places each exactly as it places main — on the
//! project's home worktree, fast-forwarded to the main branch ref, managed, launched read-only with
//! main's tool lists and `tddy-tools --mcp` as its only MCP server. A placement, a sandbox and an
//! agent that cannot be held read-only are refused naming why; `project-home` itself is still the
//! daemon's to grant (`#orchestrators` 1/11).
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-11-10-orchestrator-sessions.md
//! Changeset: docs/dev/changesets/2026-11-12-orchestrator-role.md

// Both modules are shared with the `EnsureProjectHomeSession` suites; this suite uses part of each.
#[allow(dead_code)]
mod ensure_project_home_world;
#[allow(dead_code)]
mod project_home_support;

use std::path::{Path, PathBuf};

use ensure_project_home_world::{
    a_claude_cli_spec, a_daemon_with_a_github_project_watching_trunks, a_daemon_with_a_project,
    World,
};
use project_home_support::{a_caller_token, git, PROJECT_ID};
use tddy_core::{read_changeset, write_changeset, Changeset};
use tddy_rpc::{Code, Request};
use tddy_service::proto::session::{
    DeleteSessionRequest, ResumeSessionRequest, SessionService as SessionServiceTrait,
    StartSessionRequest,
};
use tddy_testing_commons::wait::{a_capture_showing, PTY_STUB_OUTPUT};
use tddy_worktree_service::home_worktree::ensure_home_worktree;

const ORCHESTRATOR_ROLE: &str = "orchestrator";

/// Main's `--disallowedTools`: every native shell and file tool, so its only reach is the daemon's.
const MAINS_WITHDRAWN_TOOLS: [&str; 11] = [
    "Read",
    "Write",
    "Edit",
    "MultiEdit",
    "NotebookEdit",
    "Bash",
    "BashOutput",
    "KillShell",
    "Glob",
    "Grep",
    "LS",
];

/// The New-session form's start for a Claude CLI orchestrator in the project.
fn an_orchestrator_start() -> StartSessionRequest {
    StartSessionRequest {
        session_role: ORCHESTRATOR_ROLE.to_string(),
        ..a_claude_cli_spec()
    }
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|e| panic!("{} resolves: {e}", path.display()))
}

/// Whether `worktree` is detached (on no branch), as a home worktree is.
fn is_detached(worktree: &Path) -> bool {
    git(worktree, &["rev-parse", "--abbrev-ref", "HEAD"]) == "HEAD"
}

impl World {
    /// `StartSession` as the person at the browser.
    async fn a_person_starts(
        &self,
        start: StartSessionRequest,
    ) -> Result<String, tddy_rpc::Status> {
        self.home
            .service
            .start_session(Request::direct(StartSessionRequest {
                session_token: a_caller_token().to_string(),
                project_id: PROJECT_ID.to_string(),
                ..start
            }))
            .await
            .map(|started| started.into_inner().session_id)
    }

    async fn a_running_orchestrator(&self) -> String {
        self.a_person_starts(an_orchestrator_start())
            .await
            .expect("a person starts an orchestrator")
    }

    /// Where the project keeps a session's own home worktree: a detached checkout at the trunk,
    /// one per project-home or orchestrator session.
    fn the_session_home_worktree(&self, session_id: &str) -> PathBuf {
        tddy_core::worktree_dir(self.repo.path())
            .join(PROJECT_ID)
            .join("homes")
            .join(session_id)
    }

    /// The project's shared home worktree, made as an ensure made it before sessions had their
    /// own: detached at the main branch ref.
    fn the_shared_home_worktree_made(&self) -> PathBuf {
        ensure_home_worktree(
            self.repo.path(),
            &tddy_core::worktree_dir(self.repo.path()),
            PROJECT_ID,
            "origin/main",
        )
        .expect("the shared home worktree is made")
    }

    /// Point `session_id`'s records back at the project's shared home worktree, as a session
    /// placed before sessions had their own home worktrees records: its metadata names the shared
    /// home, and its changeset names no worktree of its own.
    fn points_the_record_at_the_shared_home(&self, session_id: &str) {
        let shared = self.the_shared_home_worktree_made();
        let dir = self.home.data.path().join("sessions").join(session_id);
        let mut metadata = self.metadata_of(session_id);
        metadata.repo_path = Some(shared.to_string_lossy().into_owned());
        self.rewrite_metadata_of(session_id, &metadata);
        let changeset = read_changeset(&dir).expect("the session's changeset reads");
        write_changeset(
            &dir,
            &Changeset {
                worktree: None,
                repo_path: None,
                ..changeset
            },
        )
        .expect("the changeset is rewritten");
    }

    fn worktree_of(&self, session_id: &str) -> PathBuf {
        PathBuf::from(
            self.metadata_of(session_id)
                .repo_path
                .expect("the session has a worktree"),
        )
    }

    /// What `session_id`'s agent was launched with, once the stub `claude` has echoed all of it.
    async fn launch_of(&self, session_id: &str) -> ALaunch {
        let handle = self
            .home
            .manager
            .get(session_id)
            .await
            .expect("the agent is running");
        ALaunch {
            shown: a_capture_showing(
                &handle.capture,
                "ENVDUMP TDDY_REMOTE_DAEMON_SOCKET=[",
                PTY_STUB_OUTPUT,
            )
            .await,
        }
    }
}

/// One launch of the stub `claude`, as it echoed its argv.
struct ALaunch {
    shown: String,
}

impl ALaunch {
    fn argv(&self) -> &str {
        let start = self.shown.find("ARGV: ").expect("the stub echoed its argv") + "ARGV: ".len();
        let rest = &self.shown[start..];
        rest[..rest.find(['\r', '\n']).unwrap_or(rest.len())].trim_end()
    }

    fn values_of(&self, flag: &str) -> Vec<&str> {
        self.argv()
            .split(' ')
            .collect::<Vec<_>>()
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1])
            .collect()
    }

    /// The MCP config the agent was told to load.
    fn mcp_config(&self) -> serde_json::Value {
        let path = self.values_of("--mcp-config");
        let path = path.first().expect("the agent was given an MCP config");
        serde_json::from_str(&std::fs::read_to_string(path).expect("the MCP config exists"))
            .expect("the MCP config is JSON")
    }
}

#[tokio::test]
async fn a_person_starts_an_orchestrator_on_the_home_worktree_read_only() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a project with no main
    let world = a_daemon_with_a_project();

    // When a person starts a Claude CLI session asking for the orchestrator role
    let orchestrator = world.a_running_orchestrator().await;

    // Then its record holds the role, managed, on the project's home worktree
    let recorded = world.metadata_of(&orchestrator);
    assert_eq!(
        (
            recorded.session_role.as_deref(),
            recorded.managed_codebase,
            recorded.project_id.as_str(),
        ),
        (Some(ORCHESTRATOR_ROLE), true, PROJECT_ID)
    );
    assert_eq!(
        canonical(&world.worktree_of(&orchestrator)),
        canonical(&world.the_session_home_worktree(&orchestrator))
    );
    // And its agent was launched read-only, as main is: the role was on record before it spawned
    let launch = world.launch_of(&orchestrator).await;
    assert!(
        launch
            .values_of("--allowedTools")
            .contains(&"mcp__tddy-tools__ListProjectSessions"),
        "pre-approved main's tool set; argv: {}",
        launch.argv()
    );
    assert_eq!(launch.values_of("--disallowedTools"), MAINS_WITHDRAWN_TOOLS);
    assert!(
        launch.argv().contains("--strict-mcp-config"),
        "loads no MCP config but its own; argv: {}",
        launch.argv()
    );
    let servers = launch.mcp_config()["mcpServers"].clone();
    assert_eq!(
        servers
            .as_object()
            .map(|s| s.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["tddy-tools".to_string()])
    );
    assert_eq!(servers["tddy-tools"]["args"], serde_json::json!(["--mcp"]));
}

#[tokio::test]
async fn each_of_main_and_the_orchestrators_runs_in_its_own_home_worktree() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a running main
    let world = a_daemon_with_a_project();
    let main = world.a_running_main().await.session_id;

    // When a person starts two orchestrators beside it
    let first = world.a_running_orchestrator().await;
    let second = world.a_running_orchestrator().await;

    // Then each runs in its own home worktree, named for its session, and main is still the
    // project's main
    let worktrees: Vec<PathBuf> = [&main, &first, &second]
        .into_iter()
        .map(|id| canonical(&world.worktree_of(id)))
        .collect();
    let own: Vec<PathBuf> = [&main, &first, &second]
        .into_iter()
        .map(|id| canonical(&world.the_session_home_worktree(id)))
        .collect();
    assert_eq!(
        worktrees, own,
        "each runs in the home worktree named for it"
    );
    assert_eq!(
        worktrees.len(),
        std::collections::HashSet::<PathBuf>::from_iter(worktrees.iter().cloned()).len(),
        "no two of them share a worktree"
    );
    for session_id in [&main, &first, &second] {
        assert!(world.is_served(session_id).await, "{session_id} runs");
    }
    assert_eq!(world.recorded_main(), Some(main));
}

#[tokio::test]
async fn an_orchestrator_naming_a_placement_or_sandbox_is_refused_naming_the_field() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_daemon_with_a_project();
    let placements = [
        (
            "sandbox",
            StartSessionRequest {
                sandbox: true,
                ..an_orchestrator_start()
            },
        ),
        (
            "sandboxed_codebase",
            StartSessionRequest {
                sandboxed_codebase: true,
                ..an_orchestrator_start()
            },
        ),
        (
            "codebase_daemon_instance_id",
            StartSessionRequest {
                codebase_daemon_instance_id: "another-host".to_string(),
                ..an_orchestrator_start()
            },
        ),
        (
            "ssh_config_host",
            StartSessionRequest {
                ssh_config_host: "build-box".to_string(),
                ..an_orchestrator_start()
            },
        ),
    ];

    // When each is asked for
    let mut refusals = Vec::new();
    for (field, start) in placements {
        let refusal = world
            .a_person_starts(start)
            .await
            .expect_err("a placement is refused for an orchestrator");
        refusals.push((field, refusal.code(), refusal.message().contains(field)));
    }

    // Then each is refused as a malformed request naming its field, and nothing was started
    assert_eq!(
        refusals,
        vec![
            ("sandbox", Code::InvalidArgument, true),
            ("sandboxed_codebase", Code::InvalidArgument, true),
            ("codebase_daemon_instance_id", Code::InvalidArgument, true),
            ("ssh_config_host", Code::InvalidArgument, true),
        ]
    );
    assert_eq!(world.session_dirs(), 0);
}

#[tokio::test]
async fn an_orchestrator_on_an_agent_without_project_home_main_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_daemon_with_a_project();

    // When a person asks for an orchestrator on Cursor CLI, whose spec declares no project_home_main
    let refusal = world
        .a_person_starts(StartSessionRequest {
            session_type: "cursor-cli".to_string(),
            model: "composer-2.5".to_string(),
            ..an_orchestrator_start()
        })
        .await
        .expect_err("an agent that cannot be held read-only is refused");

    // Then it is refused naming the type, and nothing was started
    assert_eq!(
        refusal.code(),
        Code::FailedPrecondition,
        "{}",
        refusal.message()
    );
    assert!(
        refusal.message().contains("cursor-cli"),
        "names the type: {}",
        refusal.message()
    );
    assert_eq!(world.session_dirs(), 0);
}

#[tokio::test]
async fn a_started_orchestrators_own_home_worktree_is_at_the_trunks_tip() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a running main on its home worktree, and the main branch moved on since
    let world = a_daemon_with_a_project();
    world.a_running_main().await;
    let moved_to = world.advance_origin_main();

    // When a person starts an orchestrator
    let orchestrator = world.a_running_orchestrator().await;

    // Then the home worktree it alone runs on is at the main branch's new tip
    assert_eq!(
        git(&world.worktree_of(&orchestrator), &["rev-parse", "HEAD"]),
        moved_to
    );
}

// ── the trunk watch: orchestrators alone subscribe, at start and at resume (`#orchestra` 5/9) ──

impl World {
    /// `ResumeSession` of a stopped session, as the person at the browser.
    async fn a_person_resumes(&self, session_id: &str) {
        self.home
            .service
            .resume_session(Request::direct(ResumeSessionRequest {
                session_token: a_caller_token().to_string(),
                session_id: session_id.to_string(),
                legacy_connect: false,
            }))
            .await
            .unwrap_or_else(|status| panic!("{session_id} resumes: {status:?}"));
    }

    /// The projects whose trunk the daemon watches.
    fn the_watched_trunks(&self) -> Vec<String> {
        self.home
            .service
            .trunk_watcher()
            .expect("the daemon watches trunks")
            .live_pollers()
    }

    /// Drop `session_id`'s trunk subscription, as the watch's liveness sweep drops a stopped one.
    fn the_sweep_drops(&self, session_id: &str) {
        self.home
            .service
            .trunk_watcher()
            .expect("the daemon watches trunks")
            .unsubscribe(session_id);
    }
}

#[tokio::test]
async fn an_orchestrator_that_starts_watches_its_projects_trunk() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a project on GitHub, on a daemon that watches trunks
    let world = a_daemon_with_a_github_project_watching_trunks();

    // When a person starts an orchestrator
    world.a_running_orchestrator().await;

    // Then the project's trunk is watched
    assert_eq!(world.the_watched_trunks(), vec![PROJECT_ID.to_string()]);
}

#[tokio::test]
async fn an_orchestrator_that_resumes_watches_its_projects_trunk_again() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a stopped orchestrator, its subscription swept
    let world = a_daemon_with_a_github_project_watching_trunks();
    let orchestrator = world.a_running_orchestrator().await;
    world.stop(&orchestrator).await;
    world.the_sweep_drops(&orchestrator);
    assert_eq!(world.the_watched_trunks(), Vec::<String>::new());

    // When a person resumes it
    world.a_person_resumes(&orchestrator).await;

    // Then the project's trunk is watched again
    assert_eq!(world.the_watched_trunks(), vec![PROJECT_ID.to_string()]);
}

#[tokio::test]
async fn a_session_that_is_not_an_orchestrator_watches_no_trunk_when_it_starts_or_resumes() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a project on GitHub, on a daemon that watches trunks
    let world = a_daemon_with_a_github_project_watching_trunks();

    // When a person starts an ordinary Claude CLI session of the project
    let session = world
        .a_person_starts(a_claude_cli_spec())
        .await
        .expect("a person starts a session");

    // Then no trunk is watched
    assert_eq!(world.the_watched_trunks(), Vec::<String>::new());

    // And none is once it is stopped and resumed
    world.stop(&session).await;
    world.a_person_resumes(&session).await;
    assert_eq!(world.the_watched_trunks(), Vec::<String>::new());
}

// ── a session's own home worktree: migration and removal ─────────────────────────────────────

#[tokio::test]
async fn a_resumed_orchestrator_placed_before_per_session_homes_migrates_to_its_own() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a stopped orchestrator whose records still name the project's shared home worktree —
    // the state a session placed before sessions had their own home worktrees is in
    let world = a_daemon_with_a_project();
    let orchestrator = world.a_running_orchestrator().await;
    world.stop(&orchestrator).await;
    world.points_the_record_at_the_shared_home(&orchestrator);

    // When a person resumes it
    world.a_person_resumes(&orchestrator).await;

    // Then it runs in its own home worktree at the trunk, detached, and its records name it
    let worktree = world.worktree_of(&orchestrator);
    assert_eq!(
        canonical(&worktree),
        canonical(&world.the_session_home_worktree(&orchestrator)),
        "the orchestrator runs in the home worktree named for it"
    );
    assert_eq!(git(&worktree, &["rev-parse", "HEAD"]), world.origin_main());
    assert!(is_detached(&worktree), "on no branch");
    let dir = world.home.data.path().join("sessions").join(&orchestrator);
    let changeset = read_changeset(&dir).expect("the changeset reads");
    assert_eq!(
        changeset.worktree.as_deref(),
        worktree.to_str(),
        "the changeset records the worktree the daemon cut for it"
    );
}

#[tokio::test]
async fn deleting_a_project_home_session_removes_its_own_home_worktree_and_keeps_another_orchestrators(
) {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a project with a main and an orchestrator beside it, each in its own home worktree
    let world = a_daemon_with_a_project();
    let _main = world.a_running_main().await;
    let orchestrator = world.a_running_orchestrator().await;
    let other = world.a_running_orchestrator().await;
    let orchestrators_worktree = world.worktree_of(&orchestrator);
    let others_worktree = world.worktree_of(&other);

    // When the project-home session of `orchestrator` is deleted
    world
        .home
        .service
        .delete_session(Request::direct(DeleteSessionRequest {
            session_token: a_caller_token().to_string(),
            session_id: orchestrator.clone(),
        }))
        .await
        .expect("the session is deleted");

    // Then its own home worktree is gone with it, and the other orchestrator's is not
    assert_eq!(
        (
            orchestrators_worktree.exists(),
            others_worktree.exists(),
            world.is_served(&other).await,
        ),
        (false, true, true),
        "one session's delete removes one session's home worktree"
    );
}
