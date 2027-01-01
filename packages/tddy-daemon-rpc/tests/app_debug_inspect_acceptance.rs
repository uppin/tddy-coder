//! Acceptance test: a granted session's agent reads registered app state and runs a CSS/DOM query
//! in an attached window through the real `ExecToolService` (`#app-debug` n4,
//! PRD-2026-12-06-app-debug-inspect).
//!
//! The window is a fake page holding the real attach stream, answering `ReadState` and `QueryDom`
//! as `tddy-client-web`'s debug agent will. It runs end to end through n1's gate and n2's pump, so
//! until those are green it fails in their code (behaviour needs n4 ⇒ n2 ⇒ n1).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_app_debug::{
    AppDebug, AppDebugParts, AppDebugServiceImpl, AuditLog, RegistryProjectSource,
    SessionsDirSource, TokenCallerResolver,
};
use tddy_core::testing::a_session_metadata;
use tddy_daemon_kernel::config::AppDebugToolsConfig;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_rpc::{Request, RequestMetadata, RequestTransport};
use tddy_service_interface::proto::app_debug::{
    answer_request_request::Answer, app_debug_frame::Frame, window_request::Body,
    AnswerRequestRequest, AppDebugService, AttachWindowRequest, DomBox, DomElement, DomMatches,
    SetSessionGrantRequest, StateReaders, StateValue,
};
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::{signing_test_host, SignedTestCredentials};
use tokio_stream::StreamExt;

const TDDY_CODER_PROJECT: &str = "tddy-coder-project";
const SESSION: &str = "app-debug-inspect-session";

/// A daemon hosting the tddy-coder project, the tools switched on, one session granted, and the
/// operator's tab attached as a fake page.
struct ADaemon {
    daemon: TestDaemon,
    tools: Arc<AppDebug>,
    credentials: SignedTestCredentials,
    window_id: String,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

/// What the fake page exposes: one state reader and one drawer item.
#[derive(Clone)]
struct APage;

async fn a_daemon_with_an_attached_page(page: APage) -> ADaemon {
    let data = tempfile::tempdir().expect("no temp dir");
    let audit = tempfile::tempdir().expect("no temp dir");
    let data_dir = data.path().to_path_buf();
    write_the_tddy_coder_project(&data_dir.join("projects"));
    seed_session(&data_dir, SESSION, TDDY_CODER_PROJECT);
    let (host, credentials) = signing_test_host(
        tddy_fs_testing::disk_fs(),
        data_dir.clone(),
        tddy_sandbox_testing::a_sandbox_ports(),
    );
    let users = host.config().users.clone();
    let tools = Arc::new(AppDebug::new(AppDebugParts {
        settings: AppDebugToolsConfig {
            enabled: true,
            ..AppDebugToolsConfig::default()
        },
        projects: Arc::new(RegistryProjectSource::new(
            Arc::new(tddy_projects::project_storage::FileProjectStore::new(
                tddy_fs_testing::disk_fs(),
            )),
            Some(data_dir.clone()),
            users.clone(),
            Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
        )),
        sessions: Arc::new(SessionsDirSource::new(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            Some(data_dir.clone()),
            Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
        )),
        callers: Arc::new(TokenCallerResolver::new(
            host.session_tokens()
                .expect("the signing host holds the daemon's session tokens"),
            users,
        )),
        audit: AuditLog::at(audit.path().to_path_buf()),
    }));
    let daemon = TestDaemon::from_host(host);
    daemon.handlers().attach_app_debug(Arc::clone(&tools));
    let service = tools.service();
    service
        .set_session_grant(Request::direct(SetSessionGrantRequest {
            session_token: credentials.user_token.clone(),
            session_id: SESSION.to_string(),
            enabled: true,
        }))
        .await
        .expect("the operator switches the session on");
    let window_id = attach_the_page(&service, &credentials.user_token, page).await;
    ADaemon {
        daemon,
        tools,
        credentials,
        window_id,
        _dirs: (data, audit),
    }
}

/// Attach a fake page over HTTP and keep answering its requests in the background, as the page's
/// debug agent does. Returns the window id the daemon minted.
async fn attach_the_page(service: &AppDebugServiceImpl, user_token: &str, page: APage) -> String {
    let mut stream = service
        .attach_window(Request::with_metadata(
            AttachWindowRequest {
                session_token: user_token.to_string(),
                user_agent: "a browser".to_string(),
                page_path: "/".to_string(),
                capabilities: vec!["list".to_string(), "inspect".to_string()],
            },
            RequestMetadata::over(RequestTransport::Http),
        ))
        .await
        .expect("the operator's tab attaches")
        .into_inner();
    let window_id = match stream.next().await {
        Some(Ok(frame)) => match frame.frame {
            Some(Frame::Availability(availability)) => availability.window_id,
            other => panic!("the first frame must be Availability, was {other:?}"),
        },
        other => panic!("the attach stream must open with a frame, was {other:?}"),
    };
    let service = service.clone();
    let token = user_token.to_string();
    let answering_window = window_id.clone();
    tokio::spawn(async move {
        while let Some(Ok(frame)) = stream.next().await {
            let Some(Frame::Request(request)) = frame.frame else {
                continue;
            };
            let _ = &page;
            let answer = match request.body {
                Some(Body::ReadState(read)) if read.name.is_empty() => {
                    Answer::StateReaders(StateReaders {
                        names: vec!["sessions.runtime".to_string()],
                    })
                }
                Some(Body::ReadState(read)) => Answer::StateValue(StateValue {
                    name: read.name,
                    json: r#"{"attached":2}"#.to_string(),
                    truncated: false,
                }),
                Some(Body::QueryDom(query)) => Answer::DomMatches(DomMatches {
                    total: 1,
                    elements: vec![DomElement {
                        tag: "a".to_string(),
                        id: "item-1".to_string(),
                        classes: vec!["drawer-item".to_string()],
                        attributes: Default::default(),
                        text: format!("matched {}", query.selector),
                        r#box: Some(DomBox {
                            x: 0.0,
                            y: 0.0,
                            width: 240.0,
                            height: 32.0,
                        }),
                        visible: true,
                        styles: query
                            .styles
                            .into_iter()
                            .map(|name| (name, "block".to_string()))
                            .collect(),
                    }],
                }),
                _ => Answer::Error("not an inspect request".to_string()),
            };
            let _ = service
                .answer_request(Request::with_metadata(
                    AnswerRequestRequest {
                        session_token: token.clone(),
                        window_id: answering_window.clone(),
                        request_id: request.request_id,
                        answer: Some(answer),
                    },
                    RequestMetadata::over(RequestTransport::Http),
                ))
                .await;
        }
    });
    window_id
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
    let session_dir: PathBuf =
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
    /// Call `tool` with `args` as the session's own agent.
    async fn agent_calls(
        &self,
        tool: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, tddy_rpc::Status> {
        let response = self
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: self.credentials.agent_token_for(SESSION),
                session_id: SESSION.to_string(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await?
            .into_inner();
        assert!(!response.is_error, "{}", response.error_message);
        Ok(serde_json::from_str(&response.result_json).expect("the tool answers JSON"))
    }
}

#[tokio::test]
async fn query_dom_and_read_state_round_trip_through_an_attached_window() {
    // Given an attached page exposing one state reader and one drawer item
    let daemon = a_daemon_with_an_attached_page(APage).await;

    // When the session's agent lists the readers, reads one, and queries the drawer items
    let readers = daemon
        .agent_calls(
            "AppDebugReadState",
            serde_json::json!({ "window_id": daemon.window_id }),
        )
        .await
        .expect("the readers list");
    let state = daemon
        .agent_calls(
            "AppDebugReadState",
            serde_json::json!({ "window_id": daemon.window_id, "name": "sessions.runtime" }),
        )
        .await
        .expect("a reader reads");
    let dom = daemon
        .agent_calls(
            "AppDebugQueryDom",
            serde_json::json!({
                "window_id": daemon.window_id,
                "selector": ".drawer-item",
                "styles": ["display"]
            }),
        )
        .await
        .expect("the query answers");

    // Then each answer is the page's, carried through unchanged
    assert_eq!(readers["names"], serde_json::json!(["sessions.runtime"]));
    assert_eq!(state["json"], serde_json::json!(r#"{"attached":2}"#));
    assert_eq!(dom["total"], serde_json::json!(1));
    assert_eq!(
        dom["elements"][0]["text"],
        serde_json::json!("matched .drawer-item")
    );
    assert_eq!(
        dom["elements"][0]["styles"]["display"],
        serde_json::json!("block")
    );
    let _ = &daemon.tools;
}
