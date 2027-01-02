//! Acceptance tests: a granted session's agent evaluates a script in the operator's browser tab only
//! after the operator clicks Run there (`#app-debug` n3, PRD-2026-12-06-app-debug-eval-browser,
//! decision D2, threat T7).
//!
//! The window is a fake page holding the real attach stream: it answers `ApproveEval` with the
//! operator's decision and `RunApprovedEval` with the settled value, as `tddy-client-web`'s eval
//! runner will. These run end to end through n1's gate and n2's pump, so until those are green they
//! fail in their code (behaviour needs n3 ⇒ n2 ⇒ n1).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_app_debug::api::audit_outcome::AuditOutcome;
use tddy_app_debug::{
    AppDebug, AppDebugParts, AppDebugServiceImpl, AuditLog, RegistryProjectSource,
    SessionsDirSource, TokenCallerResolver,
};
use tddy_core::testing::a_session_metadata;
use tddy_daemon_kernel_config::AppDebugToolsConfig;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_rpc::{Request, RequestMetadata, RequestTransport};
use tddy_service_interface::proto::app_debug::{
    answer_request_request::Answer, app_debug_frame::Frame, eval_result::Outcome,
    window_request::Body, AnswerRequestRequest, AppDebugService, AttachWindowRequest, EvalApproval,
    EvalResult, SetSessionGrantRequest,
};
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_session_lifecycle::test_util::{signing_test_host, SignedTestCredentials};
use tokio_stream::StreamExt;

const TDDY_CODER_PROJECT: &str = "tddy-coder-project";
const SESSION: &str = "app-debug-eval-session";

/// The operator at the fake page: what they click, and what the page's script settles to.
#[derive(Clone, Copy)]
enum TheOperator {
    ClicksRun,
    ClicksDeny,
}

/// What the page's runtime makes of an approved script.
#[derive(Clone)]
enum ThePageRuntime {
    SettlesTo(&'static str),
    Rejects(&'static str),
}

/// A daemon hosting the tddy-coder project, the tools on, one session granted, and the operator's
/// tab attached as a fake page that approves or denies every eval prompt.
struct ADaemon {
    daemon: TestDaemon,
    tools: Arc<AppDebug>,
    credentials: SignedTestCredentials,
    window_id: String,
    prompts: Arc<std::sync::Mutex<Vec<String>>>,
    _dirs: (tempfile::TempDir, tempfile::TempDir),
}

async fn a_daemon_with_an_attached_page(operator: TheOperator, runtime: ThePageRuntime) -> ADaemon {
    let data = tempfile::tempdir().expect("no temp dir");
    let audit = tempfile::tempdir().expect("no temp dir");
    let data_dir = data.path().to_path_buf();
    write_the_tddy_coder_project(&data_dir.join("projects"));
    seed_session(&data_dir, SESSION, TDDY_CODER_PROJECT);
    let (host, credentials) = signing_test_host(
        tddy_fs_testing::disk_fs(),
        data_dir.clone(),
        tddy_session_lifecycle_testing::a_host_assembly(),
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
            host.user_dirs(),
        )),
        sessions: Arc::new(SessionsDirSource::new(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            Some(data_dir.clone()),
            host.user_dirs(),
        )),
        callers: Arc::new(TokenCallerResolver::new(
            host.session_tokens()
                .expect("the signing host holds the daemon's session tokens"),
            users,
        )),
        audit: AuditLog::at(audit.path().to_path_buf()),
    }));
    let daemon = TestDaemon::from_host(host.with_session_tools(tddy_tool_engine::session_tools()));
    daemon.handlers().attach_app_debug(tools.clone());
    let service = tools.service();
    service
        .set_session_grant(Request::direct(SetSessionGrantRequest {
            session_token: credentials.user_token.clone(),
            session_id: SESSION.to_string(),
            enabled: true,
        }))
        .await
        .expect("the operator switches the session on");
    let prompts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let window_id = attach_the_page(
        &service,
        &credentials.user_token,
        operator,
        runtime,
        Arc::clone(&prompts),
    )
    .await;
    ADaemon {
        daemon,
        tools,
        credentials,
        window_id,
        prompts,
        _dirs: (data, audit),
    }
}

/// Attach a fake page over HTTP that shows every prompt (recording its script), decides as the
/// operator does, and runs what was approved.
async fn attach_the_page(
    service: &AppDebugServiceImpl,
    user_token: &str,
    operator: TheOperator,
    runtime: ThePageRuntime,
    prompts: Arc<std::sync::Mutex<Vec<String>>>,
) -> String {
    let mut stream = service
        .attach_window(Request::with_metadata(
            AttachWindowRequest {
                session_token: user_token.to_string(),
                user_agent: "a browser".to_string(),
                page_path: "/".to_string(),
                capabilities: vec!["list".to_string(), "eval".to_string()],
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
                Some(Body::ApproveEval(prompt)) => {
                    prompts.lock().expect("prompts").push(prompt.script);
                    Answer::EvalApproval(EvalApproval {
                        approved: matches!(operator, TheOperator::ClicksRun),
                    })
                }
                Some(Body::RunApprovedEval(_)) => Answer::EvalResult(EvalResult {
                    outcome: Some(match &runtime {
                        ThePageRuntime::SettlesTo(value) => {
                            Outcome::ValueJson((*value).to_string())
                        }
                        ThePageRuntime::Rejects(message) => Outcome::Error((*message).to_string()),
                    }),
                }),
                _ => Answer::Error("not an eval request".to_string()),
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
    /// Call `tool` with `args` as the session's own agent; the tool's own error is `Ok(Err(..))`.
    async fn agent_calls(
        &self,
        tool: &str,
        args: serde_json::Value,
    ) -> Result<Result<serde_json::Value, String>, tddy_rpc::Status> {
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
        if response.is_error {
            return Ok(Err(response.error_message));
        }
        Ok(Ok(
            serde_json::from_str(&response.result_json).expect("the tool answers JSON")
        ))
    }

    async fn agent_evaluates(
        &self,
        script: &str,
    ) -> Result<Result<serde_json::Value, String>, tddy_rpc::Status> {
        self.agent_calls(
            "AppDebugEval",
            serde_json::json!({ "window_id": self.window_id, "script": script }),
        )
        .await
    }

    fn prompts(&self) -> Vec<String> {
        self.prompts.lock().expect("prompts").clone()
    }
}

#[tokio::test]
async fn an_eval_returns_only_after_the_window_approves_it() {
    // Given the operator's tab, where the operator clicks Run
    let daemon = a_daemon_with_an_attached_page(
        TheOperator::ClicksRun,
        ThePageRuntime::SettlesTo(r#"{"title":"Tddy"}"#),
    )
    .await;

    // When the session's agent evaluates a script there
    let script = "return { title: document.title };";
    let value = daemon
        .agent_evaluates(script)
        .await
        .expect("the call is served")
        .expect("an approved script answers its value");

    // Then the operator was shown exactly that script first, and its value came back
    assert_eq!(daemon.prompts(), vec![script.to_string()]);
    assert_eq!(value, serde_json::json!({ "title": "Tddy" }));
}

#[tokio::test]
async fn an_eval_that_awaits_returns_its_settled_value_and_a_rejection_as_an_error() {
    // Given one tab whose runtime settles an awaited script, and one whose script rejects
    let settles =
        a_daemon_with_an_attached_page(TheOperator::ClicksRun, ThePageRuntime::SettlesTo("42"))
            .await;
    let rejects = a_daemon_with_an_attached_page(
        TheOperator::ClicksRun,
        ThePageRuntime::Rejects("TypeError: boom"),
    )
    .await;

    // When each is asked to evaluate an awaiting script
    let script = "await new Promise((r) => setTimeout(r, 10)); return 42;";
    let settled = settles.agent_evaluates(script).await.expect("served");
    let rejected = rejects.agent_evaluates(script).await.expect("served");

    // Then the settled value comes back, and the rejection is the tool's error
    assert_eq!(settled, Ok(serde_json::json!(42)));
    assert_eq!(rejected, Err("TypeError: boom".to_string()));
}

#[tokio::test]
async fn a_denied_eval_is_refused_and_audited_with_the_full_script_and_its_hash() {
    // Given the operator's tab, where the operator clicks Deny
    let daemon =
        a_daemon_with_an_attached_page(TheOperator::ClicksDeny, ThePageRuntime::SettlesTo("null"))
            .await;

    // When the session's agent asks to evaluate a script
    let script = "return localStorage.getItem('tddy_refresh_token');";
    let refused = daemon
        .agent_evaluates(script)
        .await
        .expect_err("a denied eval is refused");

    // Then it is refused, and the audit holds the full script, its SHA-256 and the denial
    assert_eq!(
        refused.code,
        tddy_rpc::Code::PermissionDenied,
        "{}",
        refused.message
    );
    let records = daemon
        .tools
        .audit()
        .latest(10)
        .expect("the audit trail is readable");
    let requested = records
        .iter()
        .find(|record| record.phase == AuditOutcome::Requested && record.tool == "AppDebugEval")
        .expect("the eval was written ahead");
    assert!(
        requested.args_json.contains(script),
        "{}",
        requested.args_json
    );
    assert!(
        requested.args_sha256.len() == 64
            && requested
                .args_sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "the arguments' SHA-256 is recorded beside them: {}",
        requested.args_sha256
    );
    assert!(records.iter().any(
        |record| record.audit_id == requested.audit_id && record.phase == AuditOutcome::Denied
    ));
}
