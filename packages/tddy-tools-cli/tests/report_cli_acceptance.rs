//! `tddy-tools report` (`#queue-truth` 11/12): a session reports its progress to its own work item,
//! run as a jailed session runs it — its tool socket (`TDDY_SANDBOX_TOOL_IPC`) in its environment.
//!
//! The daemon is a stand-in on that socket: it keeps every call's arguments and answers
//! `work_item_report` as the queue's host does — by taking the report, or by refusing it with a
//! reason. The command's stdout, exit code, stderr and the call it made are its whole interface, so
//! this suite runs the real binary and asserts on exactly those.
//!
//! Feature: docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-session-reports.md

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use assert_cmd::Command;
use prost::Message as _;
use serde_json::{json, Value};
use tddy_rpc::{RpcMessage, RpcResult, RpcService, Status};
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};

const WORK_ITEM_REPORT: &str = "work_item_report";
const OWNER: &str = "01900000-0000-7000-8000-AABB00000900";
const REFUSAL: &str = "queue host host-a did not take the report: host-a: connection refused";

/// What the queue's host does with a report.
#[derive(Clone, Copy)]
enum Host {
    TakesIt,
    RefusesIt,
}

/// The stand-in daemon on the session's tool socket.
#[derive(Clone)]
struct ADaemon {
    host: Host,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

#[async_trait::async_trait]
impl RpcService for ADaemon {
    async fn handle_rpc(&self, service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        if (service, method) != ("exec_tools.ExecToolService", "ExecuteTool") {
            return RpcResult::Unary(Err(Status::not_found(format!(
                "this stand-in answers only ExecuteTool, not {service}/{method}"
            ))));
        }
        let request = ExecuteToolRequest::decode(message.payload.as_slice())
            .expect("the request body decodes");
        let args: Value = serde_json::from_str(&request.args_json).expect("the args are JSON");
        self.calls
            .lock()
            .expect("the calls")
            .push((request.tool_name.clone(), args.clone()));
        let response = match (request.tool_name.as_str(), self.host) {
            (WORK_ITEM_REPORT, Host::TakesIt) => ExecuteToolResponse {
                result_json: json!({ "item_id": args["item_id"], "reported": true }).to_string(),
                ..Default::default()
            },
            (WORK_ITEM_REPORT, Host::RefusesIt) => ExecuteToolResponse {
                is_error: true,
                error_message: REFUSAL.to_string(),
                ..Default::default()
            },
            (other, _) => ExecuteToolResponse {
                is_error: true,
                error_message: format!("this stand-in does not serve {other}"),
                ..Default::default()
            },
        };
        RpcResult::Unary(Ok(response.encode_to_vec()))
    }
}

/// A session's tool socket, served by the stand-in. Dropping it stops serving.
struct ATooledSession {
    socket: PathBuf,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
    serving: tokio::task::JoinHandle<()>,
    _dir: tempfile::TempDir,
}

impl ATooledSession {
    fn whose_queue_host(host: Host) -> Self {
        let dir = tempfile::tempdir().expect("the socket directory");
        let socket = dir.path().join("tool.sock");
        let listener = tokio::net::UnixListener::bind(&socket).expect("bind the tool socket");
        let calls = Arc::new(Mutex::new(Vec::new()));
        let daemon = ADaemon {
            host,
            calls: Arc::clone(&calls),
        };
        let serving = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let daemon = daemon.clone();
                tokio::spawn(async move {
                    let (read_half, write_half) = tokio::io::split(stream);
                    let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                        read_half,
                        write_half,
                        daemon,
                        tddy_rpc::RequestTransport::UnixSocket,
                    );
                    endpoint.run().await;
                });
            }
        });
        Self {
            socket,
            calls,
            serving,
            _dir: dir,
        }
    }

    fn calls(&self) -> Vec<(String, Value)> {
        self.calls.lock().expect("the calls").clone()
    }
}

impl Drop for ATooledSession {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

/// The routes to a daemon a test's own environment may carry, which the session must not inherit.
const INHERITED_ROUTES: [&str; 7] = [
    "TDDY_SOCKET",
    "TDDY_REMOTE_SESSION_ID",
    "TDDY_REMOTE_DAEMON_URL",
    "TDDY_REMOTE_DAEMON_SOCKET",
    "TDDY_REMOTE_LIVEKIT_URL",
    "TDDY_REMOTE_LIVEKIT_ROOM",
    "TDDY_REMOTE_LIVEKIT_TOKEN",
];

/// `tddy-tools report` as a jailed session runs it.
fn report_from(session: &ATooledSession, args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    for inherited in INHERITED_ROUTES {
        cmd.env_remove(inherited);
    }
    cmd.env("TDDY_SANDBOX_TOOL_IPC", &session.socket)
        .arg("report")
        .args(["--queue", OWNER, "--item", "n11"])
        .args(args);
    cmd.output().expect("tddy-tools report runs")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tddy_tools_report_prints_the_answer_when_the_queue_host_takes_the_report() {
    // Given a queue host that takes reports
    let session = ATooledSession::whose_queue_host(Host::TakesIt);

    // When the session reports a status, a note and a badge
    let ran = report_from(
        &session,
        &[
            "--status",
            "red phase done",
            "--note",
            "contract pushed",
            "--badge",
            "phase=red:warning",
        ],
    );

    // Then it exits zero with the daemon's answer, having called the tool with the report
    assert_eq!(
        (
            ran.status.success(),
            serde_json::from_slice::<Value>(&ran.stdout).expect("one JSON line")["reported"]
                .clone(),
            session.calls(),
        ),
        (
            true,
            json!(true),
            vec![(
                WORK_ITEM_REPORT.to_string(),
                json!({
                    "queue_id": OWNER,
                    "item_id": "n11",
                    "status": "red phase done",
                    "note": "contract pushed",
                    "badges": [{ "key": "phase", "text": "red", "tone": "warning" }],
                })
            )],
        )
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tddy_tools_report_exits_non_zero_when_the_report_is_not_delivered() {
    // Given a queue host that refuses the report
    let session = ATooledSession::whose_queue_host(Host::RefusesIt);

    // When the session reports
    let ran = report_from(&session, &["--status", "red phase done"]);

    // Then it exits non-zero, printing nothing on stdout and the reason on stderr
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(
        (
            ran.status.success(),
            ran.stdout.is_empty(),
            stderr.contains(REFUSAL)
        ),
        (false, true, true),
        "stderr: {stderr}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tddy_tools_report_with_nothing_to_report_makes_no_call() {
    // Given any daemon
    let session = ATooledSession::whose_queue_host(Host::TakesIt);

    // When the session reports nothing
    let ran = report_from(&session, &[]);

    // Then it fails naming what to give, and the daemon was not asked
    assert_eq!(
        (
            ran.status.success(),
            String::from_utf8_lossy(&ran.stderr).contains("nothing to report"),
            session.calls().len(),
        ),
        (false, true, 0)
    );
}
