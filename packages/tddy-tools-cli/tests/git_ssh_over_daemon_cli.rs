//! `tddy-tools git-ssh` on a target, where the agent has no toolcall socket: it asks the session's
//! daemon over the own-session path `tddy-tools notify` uses (`SettleOwnSshKey`), then runs
//! `ssh -o BatchMode=yes` — or exits non-zero, and never runs ssh (`#key-unlock` 7/7).
//!
//! The daemon is a fake activity service on an agent-tool socket, recording what it is sent; `ssh`
//! is a stand-in on `PATH` that records its arguments.

use std::sync::{Arc, Mutex};

use assert_cmd::Command;
use prost::Message as _;
use tddy_rpc::{MultiRpcService, RpcMessage, RpcResult, RpcService, ServiceEntry};
use tddy_service::proto::activity::{
    OwnSshKeyOutcome, SettleOwnSshKeyRequest, SettleOwnSshKeyResponse,
};
use tddy_service::session_activity::notify_env;

const SESSION_ID: &str = "01900000-0000-7000-8000-AABB00000B01";
const OS_USER: &str = "ada";
const HOOK_TOKEN: &str = "tok-git-ssh-cli";
const THE_REFUSAL: &str = "the key ~/.ssh/id_ed25519 on ssh target build-box could not be loaded";
const GIT_PASSES: [&str; 4] = [
    "-p",
    "2222",
    "git@github.com",
    "git-upload-pack 'acme/alpha.git'",
];

type Recorded = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A daemon answering every `SettleOwnSshKey` with `answer`.
struct ADaemon {
    answer: SettleOwnSshKeyResponse,
    calls: Recorded,
}

#[async_trait::async_trait]
impl RpcService for ADaemon {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        self.calls
            .lock()
            .unwrap()
            .push((method.to_string(), message.payload.clone()));
        RpcResult::Unary(Ok(self.answer.encode_to_vec()))
    }
}

struct AnAgentToolSocket {
    path: std::path::PathBuf,
    calls: Recorded,
    serving: tokio::task::JoinHandle<()>,
}

impl AnAgentToolSocket {
    fn answering(answer: SettleOwnSshKeyResponse, tag: &str) -> Self {
        let calls: Recorded = Arc::new(Mutex::new(Vec::new()));
        let path = short_ipc_socket_path_on(&tddy_fs::DiskFs, tag);
        let _ = std::fs::remove_file(&path);
        let listener = tokio::net::UnixListener::bind(&path).expect("bind the agent-tool socket");
        let served = Arc::clone(&calls);
        let serving = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let calls = Arc::clone(&served);
                let answer = answer.clone();
                tokio::spawn(async move {
                    let (read_half, write_half) = tokio::io::split(stream);
                    let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                        read_half,
                        write_half,
                        MultiRpcService::new(vec![ServiceEntry {
                            name: tddy_service::session_activity::ACTIVITY_SERVICE,
                            service: Arc::new(ADaemon { answer, calls }) as Arc<dyn RpcService>,
                        }]),
                        tddy_rpc::RequestTransport::UnixSocket,
                    );
                    endpoint.run().await;
                });
            }
        });
        Self {
            path,
            calls,
            serving,
        }
    }

    fn the_request(&self) -> Option<SettleOwnSshKeyRequest> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .find(|(method, _)| method == "SettleOwnSshKey")
            .map(|(_, body)| SettleOwnSshKeyRequest::decode(body.as_slice()).expect("decodes"))
    }
}

impl Drop for AnAgentToolSocket {
    fn drop(&mut self) {
        self.serving.abort();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// A `PATH` whose `ssh` writes its arguments to `<dir>/ssh-args` and its `SSH_AUTH_SOCK` to
/// `<dir>/ssh-auth-sock`.

/// The sandbox `:api`'s short tool-IPC socket path for `tag`, over the canonical per-user temp dir
/// the disk filesystem answers — what `tddy_sandbox::short_ipc_socket_path_on` was.
fn short_ipc_socket_path_on(fs: &dyn tddy_fs_contract::Fs, tag: &str) -> std::path::PathBuf {
    let temp_dir = fs
        .canonicalize(&std::env::temp_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    tddy_sandbox_api::api::SandboxSpec::short_ipc_socket_path(|| temp_dir, tag)
}

fn a_stand_in_ssh() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt as _;
    let dir = tempfile::tempdir().unwrap();
    let ssh = dir.path().join("ssh");
    std::fs::write(
        &ssh,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nprintf '%s' \"${{SSH_AUTH_SOCK-}}\" > '{}'\n",
            dir.path().join("ssh-args").display(),
            dir.path().join("ssh-auth-sock").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

/// `tddy-tools git-ssh` as a target session's agent runs it: no toolcall socket, the session's
/// credentials in its environment, the daemon on its agent-tool socket.
async fn git_runs_the_wrapper_on_a_target(
    socket: &AnAgentToolSocket,
    ssh: &tempfile::TempDir,
) -> std::process::Output {
    let mut cmd: Command = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    cmd.current_dir(std::env::temp_dir())
        .env_remove("TDDY_SOCKET")
        .env_remove("SSH_AUTH_SOCK")
        .env("PATH", format!("{}:/usr/bin:/bin", ssh.path().display()))
        .env(notify_env::SESSION_ID, SESSION_ID)
        .env(notify_env::OS_USER, OS_USER)
        .env(notify_env::HOOK_TOKEN, HOOK_TOKEN)
        .env_remove(notify_env::DAEMON_URL)
        .env(notify_env::DAEMON_SOCKET, &socket.path)
        .arg("git-ssh")
        .args(GIT_PASSES);
    tokio::task::spawn_blocking(move || {
        cmd.timeout(std::time::Duration::from_secs(10))
            .output()
            .expect("the wrapper ran")
    })
    .await
    .expect("the wrapper ran to completion")
}

#[tokio::test(flavor = "multi_thread")]
async fn git_ssh_on_a_target_asks_over_the_daemon_then_runs_ssh_in_batch_mode() {
    // Given a target session whose daemon makes the key usable
    let socket = AnAgentToolSocket::answering(
        SettleOwnSshKeyResponse {
            outcome: OwnSshKeyOutcome::Ready as i32,
            reason: String::new(),
            agent_socket: String::new(),
        },
        "gsr",
    );
    let ssh = a_stand_in_ssh();

    // When git runs the wrapper
    let ran = git_runs_the_wrapper_on_a_target(&socket, &ssh).await;

    // Then the daemon was asked for this session, about git's destination, and ssh ran in batch
    // mode with git's arguments
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(
        socket.the_request(),
        Some(SettleOwnSshKeyRequest {
            session_id: SESSION_ID.to_string(),
            hook_token: HOOK_TOKEN.to_string(),
            os_user: OS_USER.to_string(),
            host: "github.com".to_string(),
            options: ["-p", "2222", "-l", "git"].map(String::from).to_vec(),
        })
    );
    let mut expected = vec!["-o".to_string(), "BatchMode=yes".to_string()];
    expected.extend(GIT_PASSES.map(String::from));
    let ran_with: Vec<String> = std::fs::read_to_string(ssh.path().join("ssh-args"))
        .expect("ssh ran")
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(ran_with, expected);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_from_the_daemon_exits_non_zero_with_its_reason_and_ssh_never_runs() {
    // Given a daemon that cannot make the key usable
    let socket = AnAgentToolSocket::answering(
        SettleOwnSshKeyResponse {
            outcome: OwnSshKeyOutcome::Refused as i32,
            reason: THE_REFUSAL.to_string(),
            agent_socket: String::new(),
        },
        "gsx",
    );
    let ssh = a_stand_in_ssh();

    // When git runs the wrapper
    let ran = git_runs_the_wrapper_on_a_target(&socket, &ssh).await;

    // Then git is told why, and ssh did not run
    assert!(!ran.status.success());
    assert!(
        String::from_utf8_lossy(&ran.stderr).contains(THE_REFUSAL),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!ssh.path().join("ssh-args").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn git_ssh_over_daemon_exports_the_settled_agent_socket_to_ssh() {
    // Given a daemon host whose Ready answer carries the OS user's settled ssh-agent socket,
    // and an agent environment with SSH_AUTH_SOCK unset
    let agent_socket = "/run/user/1000/openssh_agent";
    let socket = AnAgentToolSocket::answering(
        SettleOwnSshKeyResponse {
            outcome: OwnSshKeyOutcome::Ready as i32,
            reason: String::new(),
            agent_socket: agent_socket.to_string(),
        },
        "gsa",
    );
    let ssh = a_stand_in_ssh();

    // When git runs tddy-tools git-ssh
    let ran = git_runs_the_wrapper_on_a_target(&socket, &ssh).await;

    // Then ssh receives SSH_AUTH_SOCK pointing at the settled agent socket
    assert!(ran.status.success(), "{ran:?}");
    let seen_socket =
        std::fs::read_to_string(ssh.path().join("ssh-auth-sock")).expect("ssh recorded env");
    assert_eq!(seen_socket, agent_socket);
}
