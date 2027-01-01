//! Acceptance tests: a granted session's agent tails an attached window's DEBUG logs and sets its
//! `debug` mask through the real `ExecToolService` (`#app-debug` n2, PRD-2026-12-06-app-debug-logs).
//!
//! The window is a fake page: it holds the real attach stream and answers each `WindowRequest` with
//! `AnswerRequest`, as `tddy-client-web`'s debug agent will. These tests run end to end through
//! n1's gate, so until n1 is green they fail in n1's code (behaviour need n2 ⇒ n1).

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
    answer_request_request::Answer, app_debug_frame::Frame, set_log_level::Change,
    window_request::Body, AnswerRequestRequest, AppDebugService, AttachWindowRequest, LogLevel,
    LogLine, LogLines, SetSessionGrantRequest,
};
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::{signing_test_host, SignedTestCredentials};
use tokio_stream::StreamExt;

const TDDY_CODER_PROJECT: &str = "tddy-coder-project";
const SESSION: &str = "app-debug-logs-session";
const CONFIGURED_MASK: &str = "tddy:term:*";

/// A daemon hosting the tddy-coder project, the tools switched on, one session granted, and the
/// operator's tab attached as a fake page.
struct ADaemon {
    daemon: TestDaemon,
    tools: Arc<AppDebug>,
    credentials: SignedTestCredentials,
    window_id: String,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

/// What the fake page holds: its captured lines and its mask.
#[derive(Clone)]
struct APage {
    lines: Vec<LogLine>,
    mask: Arc<std::sync::Mutex<String>>,
}

fn a_page_that_logged(lines: Vec<LogLine>) -> APage {
    APage {
        lines,
        mask: Arc::new(std::sync::Mutex::new(CONFIGURED_MASK.to_string())),
    }
}

fn a_line(seq: u64, namespace: &str, text: &str) -> LogLine {
    LogLine {
        seq,
        at_unix_ms: 1_000 + seq as i64,
        level: "debug".to_string(),
        namespace: namespace.to_string(),
        text: text.to_string(),
    }
}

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
                capabilities: vec!["list".to_string(), "logs".to_string()],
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
            let answer = match request.body {
                Some(Body::ReadLogs(read)) => {
                    let lines: Vec<LogLine> = page
                        .lines
                        .iter()
                        .filter(|line| line.seq >= read.cursor)
                        .cloned()
                        .collect();
                    let next_cursor = lines.last().map_or(read.cursor, |line| line.seq + 1);
                    Answer::LogLines(LogLines { lines, next_cursor })
                }
                Some(Body::GetLogLevel(_)) => Answer::LogLevel(LogLevel {
                    mask: page.mask.lock().expect("mask").clone(),
                    namespaces_seen: vec![],
                }),
                Some(Body::SetLogLevel(set)) => {
                    if let Some(Change::Mask(mask)) = set.change {
                        *page.mask.lock().expect("mask") = mask;
                    }
                    Answer::LogLevel(LogLevel {
                        mask: page.mask.lock().expect("mask").clone(),
                        namespaces_seen: vec![],
                    })
                }
                // This fake page answers log questions only; an eval prompt or an inspect request
                // reaching it is not a scenario these tests set up.
                Some(
                    Body::ApproveEval(_)
                    | Body::RunApprovedEval(_)
                    | Body::ReadState(_)
                    | Body::QueryDom(_),
                ) => Answer::Error("this fake page answers log questions only".to_string()),
                None => Answer::Error("an empty request".to_string()),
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
async fn read_logs_returns_a_tddy_debug_line_logged_after_attach() {
    // Given an attached page that has logged two lines since it attached
    let daemon = a_daemon_with_an_attached_page(a_page_that_logged(vec![
        a_line(0, "tddy:rpc:livekit-transport", "connected to room"),
        a_line(1, "tddy:term:replay", "replayed 42 frames"),
    ]))
    .await;

    // When the session's agent tails its logs from the start
    let tail = daemon
        .agent_calls(
            "AppDebugReadLogs",
            serde_json::json!({ "window_id": daemon.window_id, "cursor": 0 }),
        )
        .await
        .expect("a granted session tails an attached window");

    // Then both lines come back in order, with the cursor to read on from
    let texts: Vec<&str> = tail["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .map(|line| line["text"].as_str().expect("text"))
        .collect();
    assert_eq!(texts, vec!["connected to room", "replayed 42 frames"]);
    assert_eq!(tail["next_cursor"], serde_json::json!(2));
    let _ = &daemon.tools;
}

#[tokio::test]
async fn set_log_level_changes_the_windows_mask_and_rejects_non_tddy_namespaces() {
    // Given an attached page on its configured mask
    let daemon = a_daemon_with_an_attached_page(a_page_that_logged(vec![])).await;

    // When the agent sets a tddy mask, then tries a namespace outside tddy:*
    let set = daemon
        .agent_calls(
            "AppDebugSetLogLevel",
            serde_json::json!({ "window_id": daemon.window_id, "mask": "tddy:rpc:*" }),
        )
        .await
        .expect("a tddy:* mask is accepted");
    let rejected = daemon
        .agent_calls(
            "AppDebugSetLogLevel",
            serde_json::json!({ "window_id": daemon.window_id, "mask": "tddy:rpc:*,express:*" }),
        )
        .await;

    // Then the window runs the new mask, and the foreign namespace is refused before reaching it
    assert_eq!(set["mask"], serde_json::json!("tddy:rpc:*"));
    let refused = rejected.expect_err("a namespace outside tddy:* must be refused");
    assert_eq!(
        refused.code,
        tddy_rpc::Code::InvalidArgument,
        "{}",
        refused.message
    );
    let read_back = daemon
        .agent_calls(
            "AppDebugGetLogLevel",
            serde_json::json!({ "window_id": daemon.window_id }),
        )
        .await
        .expect("the mask reads back");
    assert_eq!(read_back["mask"], serde_json::json!("tddy:rpc:*"));
}
