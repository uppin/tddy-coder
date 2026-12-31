//! A project's **main** set up in a sandbox: it runs in a real Seatbelt jail, so this suite is
//! macOS-only and lives where the platform sandbox backend can be installed. The daemon, project and
//! steps are those of `tddy-session-lifecycle`'s `ensure_project_home_session_acceptance`.

#![cfg(target_os = "macos")]

// Shared with `tddy-session-lifecycle`'s project-home suites, which use the rest of them.
#[allow(dead_code)]
#[path = "../../../tests/ensure_project_home_world/mod.rs"]
mod ensure_project_home_world;
#[allow(dead_code)]
#[path = "../../../tests/project_home_support/mod.rs"]
mod project_home_support;

use ensure_project_home_world::{a_claude_cli_spec, World};
use project_home_support::a_caller_token;
use tddy_rpc::Request;
use tddy_service::proto::session::{
    ListSessionsRequest, SessionEntry, SessionService as SessionServiceTrait, StartSessionRequest,
};

const PROJECT_HOME_ROLE: &str = "project-home";

impl World {
    async fn listed(&self, session_id: &str) -> SessionEntry {
        self.home
            .service
            .list_sessions(Request::direct(ListSessionsRequest {
                session_token: a_caller_token().to_string(),
                include_peers: false,
                include_starts: false,
            }))
            .await
            .expect("ListSessions")
            .into_inner()
            .sessions
            .into_iter()
            .find(|s| s.session_id == session_id)
            .expect("the session is listed")
    }
}

/// CI (ubuntu) never runs this test. Its jail is terminated when the test ends, pass or fail.
///
/// The jail launcher carries `session_role` (`#agent-tools 5/12`), so a main may be placed in a
/// sandbox.
#[tokio::test]
async fn a_project_home_main_set_up_in_a_sandbox_is_listed_with_session_role_project_home() {
    // Jails are spawned on this host's backend; the first install in a test process stands.
    let _ = tddy_daemon_sandbox_whole::install_platform_sandbox_backend();
    // And reached through the runner's host relay.
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    // Given
    let world = ensure_project_home_world::a_daemon_with_a_project_and_coding_agents(|host| {
        host.with_conversation_worktrees(std::sync::Arc::new(
            tddy_subagent_worktree::GitConversationWorktrees,
        ))
    });
    let spec = StartSessionRequest {
        sandbox: true,
        ..a_claude_cli_spec()
    };

    // When
    let set_up = world
        .set_up_main(spec)
        .await
        .expect("setting main up in a sandbox succeeds");

    // Then
    let session = set_up.session.expect("main is returned");
    let _jail = AJailGuard(world.metadata_of(&session.session_id).pid);
    let listed = world.listed(&session.session_id).await;
    assert_eq!(
        (
            set_up.outcome.as_str(),
            listed.session_role.as_str(),
            world
                .metadata_of(&session.session_id)
                .sandbox
                .unwrap_or(false),
        ),
        ("started", PROJECT_HOME_ROLE, true)
    );
}

/// Terminates a sandboxed session's jail when dropped, so a failing assertion leaves no runner
/// behind.
struct AJailGuard(Option<u32>);

impl Drop for AJailGuard {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            tddy_daemon_sandbox::sandbox_session::terminate_sandbox_process(pid);
        }
    }
}
