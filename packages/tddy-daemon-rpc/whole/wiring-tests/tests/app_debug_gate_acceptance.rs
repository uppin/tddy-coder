//! Acceptance tests: the `AppDebug*` tools are offered and served through the real `ExecToolService`
//! only past the daemon's gate (`#app-debug` n1, PRD § Gate, threats T1–T6, T13, decision D8).
//!
//! Real session tokens throughout — the operator's user token and agents' tokens minted for a named
//! session — because the gate must tell them apart where the daemon's per-RPC resolver does not.
//! Every refusal is asserted with its code, its reason, and the audit record it left.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::{
    AppDebug, AppDebugParts, AuditLog, AuditRecord, RegistryProjectSource, SessionsDirSource,
    TokenCallerResolver,
};
use tddy_core::testing::a_session_metadata;
use tddy_daemon_kernel_config::AppDebugToolsConfig;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_rpc::{Code, Request, RequestMetadata, RequestTransport};
use tddy_service_interface::proto::app_debug::{
    AppDebugService, AttachWindowRequest, ListSessionGrantsRequest, SetSessionGrantRequest,
};
use tddy_service_interface::proto::exec_tools::{
    ExecToolService, ExecuteToolRequest, ListExecToolsRequest,
};
use tddy_session_lifecycle::test_util::{signing_test_host, SignedTestCredentials};
use tokio_stream::StreamExt;

const LIST_WINDOWS: &str = "AppDebugListWindows";
const TDDY_CODER_PROJECT: &str = "tddy-coder-project";
const SESSION_A: &str = "app-debug-session-a";
const SESSION_B: &str = "app-debug-session-b";

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

/// A daemon hosting the tddy-coder project with two ordinary sessions on it, its app debug tools
/// switched on in Settings and attached to its exec-tool handlers.
struct ADaemon {
    daemon: TestDaemon,
    tools: Arc<AppDebug>,
    credentials: SignedTestCredentials,
    data_dir: PathBuf,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

fn a_daemon_hosting_tddy_coder() -> ADaemon {
    let data = tempfile::tempdir().expect("no temp dir");
    let audit = tempfile::tempdir().expect("no temp dir");
    let data_dir = data.path().to_path_buf();
    write_the_tddy_coder_project(&data_dir.join("projects"));
    for session_id in [SESSION_A, SESSION_B] {
        seed_session(&data_dir, session_id, TDDY_CODER_PROJECT);
    }
    let (host, credentials) = signing_test_host(
        tddy_fs_testing::disk_fs(),
        data_dir.clone(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    let tools = the_app_debug_tools_of(&host, &data_dir, audit.path());
    let daemon = TestDaemon::from_host(host.with_session_tools(tddy_tool_engine::session_tools()));
    daemon.handlers().attach_app_debug(tools.clone());
    ADaemon {
        daemon,
        tools,
        credentials,
        data_dir,
        _dirs: (data, audit),
    }
}

/// The tools a daemon's composition root builds — what a restart builds again from nothing.
fn the_app_debug_tools_of(
    host: &tddy_session_lifecycle::connection_service::DaemonSessionHost,
    data_dir: &Path,
    audit_dir: &Path,
) -> Arc<AppDebug> {
    let users = host.config().users.clone();
    Arc::new(AppDebug::new(AppDebugParts {
        settings: AppDebugToolsConfig {
            enabled: true,
            ..AppDebugToolsConfig::default()
        },
        projects: Arc::new(RegistryProjectSource::new(
            Arc::new(tddy_projects::project_storage::FileProjectStore::new(
                tddy_fs_testing::disk_fs(),
            )),
            Some(data_dir.to_path_buf()),
            users.clone(),
            host.user_dirs(),
        )),
        sessions: Arc::new(SessionsDirSource::new(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            Some(data_dir.to_path_buf()),
            host.user_dirs(),
        )),
        callers: Arc::new(TokenCallerResolver::new(
            host.session_tokens()
                .expect("the signing host holds the daemon's session tokens"),
            users,
        )),
        audit: AuditLog::at(audit_dir.to_path_buf()),
    }))
}

fn write_the_tddy_coder_project(projects_dir: &Path) {
    std::fs::create_dir_all(projects_dir).expect("projects dir");
    std::fs::write(
        projects_dir.join("projects.yaml"),
        format!(
            "projects:\n  - project_id: {TDDY_CODER_PROJECT}\n    name: tddy-coder\n    git_url: \"git@github.com:uppin/tddy-coder.git\"\n    main_repo_path: /tmp/tddy-coder\n"
        ),
    )
    .expect("projects.yaml");
}

fn seed_session(sessions_base: &Path, session_id: &str, project_id: &str) {
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id);
    std::fs::create_dir_all(&session_dir).expect("session dir");
    let metadata = a_session_metadata()
        .with_session_id(session_id)
        .with_project_id(project_id)
        .with_repo_path("/tmp/tddy-coder")
        .build();
    tddy_core::write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata)
        .expect("session metadata");
}

impl ADaemon {
    fn agent_token(&self, session_id: &str) -> String {
        self.credentials.agent_token_for(session_id)
    }

    async fn operator_sets_grant(&self, session_id: &str, enabled: bool) {
        self.tools
            .service()
            .set_session_grant(Request::direct(SetSessionGrantRequest {
                session_token: self.credentials.user_token.clone(),
                session_id: session_id.to_string(),
                enabled,
            }))
            .await
            .expect("the operator changes the grant");
    }

    /// The tool names the agent of `session_id` is offered.
    async fn offered_to(&self, session_id: &str) -> Vec<String> {
        self.daemon
            .list_exec_tools(Request::direct(ListExecToolsRequest {
                session_token: self.agent_token(session_id),
                daemon_instance_id: String::new(),
                session_id: session_id.to_string(),
            }))
            .await
            .expect("ListExecTools answers")
            .into_inner()
            .tools
            .into_iter()
            .map(|tool| tool.name)
            .collect()
    }

    /// `AppDebugListWindows`, called with `token` on behalf of `session_id`.
    async fn list_windows(
        &self,
        token: &str,
        session_id: &str,
        daemon_instance_id: &str,
    ) -> Result<String, tddy_rpc::Status> {
        let response = self
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: token.to_string(),
                session_id: session_id.to_string(),
                tool_name: LIST_WINDOWS.to_string(),
                args_json: "{}".to_string(),
                daemon_instance_id: daemon_instance_id.to_string(),
                conversation_id: String::new(),
            }))
            .await?
            .into_inner();
        Ok(response.result_json)
    }

    fn latest_audit(&self) -> AuditRecord {
        self.tools
            .audit()
            .latest(1)
            .expect("the audit trail is readable")
            .into_iter()
            .next()
            .expect("an audit record was written")
    }

    /// Assert `refused` carries `code`, and that the latest audit record is its refusal.
    fn expect_audited_refusal(&self, refused: &tddy_rpc::Status, code: Code, session_id: &str) {
        assert_eq!(refused.code, code, "{}", refused.message);
        let audited = self.latest_audit();
        assert_eq!(
            (
                audited.phase,
                audited.tool.as_str(),
                audited.session_id.as_str(),
                audited.reason.as_str(),
            ),
            (
                AuditOutcome::Refused,
                LIST_WINDOWS,
                session_id,
                refused.message.as_str(),
            )
        );
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn an_eligible_projects_session_is_offered_no_app_debug_tool_until_the_operator_grants_it() {
    // Given a session of the tddy-coder project, with the tools switched on in Settings
    let daemon = a_daemon_hosting_tddy_coder();
    assert!(
        !daemon
            .offered_to(SESSION_A)
            .await
            .contains(&LIST_WINDOWS.to_string()),
        "no session is offered the tools before the operator switches it on"
    );

    // When the operator switches the session on from their dashboard
    daemon.operator_sets_grant(SESSION_A, true).await;

    // Then its agent's next listing offers the tool, and only to that session
    assert!(daemon
        .offered_to(SESSION_A)
        .await
        .contains(&LIST_WINDOWS.to_string()));
    assert!(!daemon
        .offered_to(SESSION_B)
        .await
        .contains(&LIST_WINDOWS.to_string()));
}

#[tokio::test]
async fn revoking_the_grant_removes_the_tools_from_the_next_listing_and_refuses_the_next_call() {
    // Given a session the operator switched on
    let daemon = a_daemon_hosting_tddy_coder();
    daemon.operator_sets_grant(SESSION_A, true).await;
    daemon
        .list_windows(&daemon.agent_token(SESSION_A), SESSION_A, "")
        .await
        .expect("a granted session's call is served");

    // When the operator switches it off again
    daemon.operator_sets_grant(SESSION_A, false).await;

    // Then the tool leaves the next listing, and the next call is refused and audited
    assert!(!daemon
        .offered_to(SESSION_A)
        .await
        .contains(&LIST_WINDOWS.to_string()));
    let refused = daemon
        .list_windows(&daemon.agent_token(SESSION_A), SESSION_A, "")
        .await
        .expect_err("a revoked session's call must be refused");
    daemon.expect_audited_refusal(&refused, Code::PermissionDenied, SESSION_A);
}

#[tokio::test]
async fn a_session_yaml_claiming_an_eligible_project_without_a_grant_is_refused() {
    // Given a session whose own `.session.yaml` names the tddy-coder project — something the
    // session's OS user can write — but which the operator never switched on
    let daemon = a_daemon_hosting_tddy_coder();
    seed_session(
        &daemon.data_dir,
        "a-session-claiming-tddy-coder",
        TDDY_CODER_PROJECT,
    );

    // When its agent calls the tool
    let refused = daemon
        .list_windows(
            &daemon.agent_token("a-session-claiming-tddy-coder"),
            "a-session-claiming-tddy-coder",
            "",
        )
        .await
        .expect_err("a claim in the session's own file grants nothing");

    // Then the call is refused and audited
    daemon.expect_audited_refusal(
        &refused,
        Code::PermissionDenied,
        "a-session-claiming-tddy-coder",
    );
}

#[tokio::test]
async fn an_agent_token_for_session_a_cannot_use_session_bs_grant() {
    // Given session B switched on, and session A not
    let daemon = a_daemon_hosting_tddy_coder();
    daemon.operator_sets_grant(SESSION_B, true).await;

    // When A's agent calls the tool on behalf of B
    let refused = daemon
        .list_windows(&daemon.agent_token(SESSION_A), SESSION_B, "")
        .await
        .expect_err("an agent is bound to the session its token was minted for");

    // Then the call is refused and audited against the session it named
    daemon.expect_audited_refusal(&refused, Code::PermissionDenied, SESSION_B);
}

#[tokio::test]
async fn a_call_forwarded_by_a_peer_daemon_is_refused() {
    // Given a session the operator switched on
    let daemon = a_daemon_hosting_tddy_coder();
    daemon.operator_sets_grant(SESSION_A, true).await;

    // When its agent addresses the call to another daemon
    let refused = daemon
        .list_windows(&daemon.agent_token(SESSION_A), SESSION_A, "a-peer-daemon")
        .await
        .expect_err("an app debug call is never forwarded to or from a peer");

    // Then it is refused here, before any forward, and audited
    assert!(
        refused.message.contains("peer"),
        "the refusal must name the peer forward, was: {}",
        refused.message
    );
    daemon.expect_audited_refusal(&refused, Code::FailedPrecondition, SESSION_A);
}

#[tokio::test]
async fn turning_the_toggle_off_detaches_every_window_and_withdraws_the_tools() {
    // Given the operator's tab attached and a session switched on
    let daemon = a_daemon_hosting_tddy_coder();
    let mut window = daemon
        .tools
        .service()
        .attach_window(Request::with_metadata(
            AttachWindowRequest {
                session_token: daemon.credentials.user_token.clone(),
                user_agent: "a browser".to_string(),
                page_path: "/".to_string(),
                capabilities: vec!["list".to_string()],
            },
            RequestMetadata::over(RequestTransport::Http),
        ))
        .await
        .expect("the operator's tab attaches")
        .into_inner();
    window
        .next()
        .await
        .expect("the first availability frame")
        .expect("the first frame is not an error");
    daemon.operator_sets_grant(SESSION_A, true).await;

    // When the operator switches the tools off in Settings
    let operator = daemon
        .tools
        .callers()
        .resolve(&daemon.credentials.user_token)
        .await
        .expect("the operator's token resolves");
    daemon
        .tools
        .apply_settings(
            &operator,
            AppDebugToolsConfig {
                enabled: false,
                ..AppDebugToolsConfig::default()
            },
        )
        .await
        .expect("the operator switches the tools off");

    // Then the tab's attach stream ends, and the session is offered the tools no more
    let ended = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while let Some(frame) = window.next().await {
            let _ = frame;
        }
    })
    .await;
    assert!(
        ended.is_ok(),
        "the attach stream must end when the tools go off"
    );
    assert!(!daemon
        .offered_to(SESSION_A)
        .await
        .contains(&LIST_WINDOWS.to_string()));
}

#[tokio::test]
async fn a_daemon_restart_leaves_no_session_granted() {
    // Given a session the operator switched on
    let before = a_daemon_hosting_tddy_coder();
    before.operator_sets_grant(SESSION_A, true).await;
    assert!(before
        .offered_to(SESSION_A)
        .await
        .contains(&LIST_WINDOWS.to_string()));

    // When the daemon restarts: the same data directory, its tools built again from nothing
    let (host, credentials) = signing_test_host(
        tddy_fs_testing::disk_fs(),
        before.data_dir.clone(),
        tddy_session_lifecycle_testing::a_host_assembly(),
    );
    let audit = tempfile::tempdir().expect("no temp dir");
    let tools = the_app_debug_tools_of(&host, &before.data_dir, audit.path());
    let after = TestDaemon::from_host(host.with_session_tools(tddy_tool_engine::session_tools()));
    after.handlers().attach_app_debug(tools.clone());

    // Then no grant survived: none is listed, and the session's agent is offered nothing
    let grants = tools
        .service()
        .list_session_grants(Request::direct(ListSessionGrantsRequest {
            session_token: credentials.user_token.clone(),
        }))
        .await
        .expect("the operator lists the grants")
        .into_inner()
        .grants;
    assert!(grants.is_empty(), "grants live in memory only: {grants:?}");
    let offered: Vec<String> = after
        .list_exec_tools(Request::direct(ListExecToolsRequest {
            session_token: credentials.agent_token_for(SESSION_A),
            daemon_instance_id: String::new(),
            session_id: SESSION_A.to_string(),
        }))
        .await
        .expect("ListExecTools answers")
        .into_inner()
        .tools
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    assert!(!offered.contains(&LIST_WINDOWS.to_string()));
}
