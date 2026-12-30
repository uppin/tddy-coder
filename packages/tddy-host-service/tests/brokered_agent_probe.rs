//! Brokered SSH-agent discovery & probing contract (`#supervised-rpi5 3/5`):
//! cross-user supervised hosts discover `/run/user/<uid>/*` sockets and list keys through
//! `UserProcesses` without touching `/run/user/<uid>` in-process.

#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_host_service::host_tooling::ProbeOutcome;
use tddy_host_service::ssh_agent::brokered::{
    BrokeredAgentSockets, AGENT_KEYS_BEGIN, AGENT_KEYS_END, AGENT_NONE_SENTINEL,
    AGENT_SOCKET_SENTINEL,
};
use tddy_host_service::ssh_agent::{AgentKey, AgentSocketResolver, SshAgentProbe};
use tddy_spawn_api::api::user_processes::{
    CaptureAsUser, SpawnedAsUser, UserProcesses, UserRunOutput, UserRunRefused,
};

/// Deterministic fake supervised `UserProcesses` returning a canned stdout/stderr/exit or transport
/// Err.
#[derive(Debug)]
struct StubUserRunner {
    response: Result<UserRunOutput, String>,
}

impl StubUserRunner {
    fn returning_stdout(stdout: String) -> Arc<dyn UserProcesses> {
        Arc::new(Self {
            response: Ok(UserRunOutput {
                status: 0,
                stdout: stdout.into_bytes(),
                stderr: Vec::new(),
            }),
        })
    }

    fn failing_with(message: &str) -> Arc<dyn UserProcesses> {
        Arc::new(Self {
            response: Err(message.to_string()),
        })
    }
}

impl UserProcesses for StubUserRunner {
    fn is_supervised(&self) -> bool {
        true
    }

    fn run_blocking(
        &self,
        _os_user: &str,
        _program: &Path,
        _args: &[String],
    ) -> Result<UserRunOutput, String> {
        self.response.clone()
    }

    fn start_output_as_user(
        &self,
        _os_user: &str,
        program: &Path,
        _args: &[String],
    ) -> Result<SpawnedAsUser, String> {
        unreachable!("{} was started without the broker", program.display())
    }

    fn run_output_as_user(
        &self,
        _os_user: &str,
        program: &Path,
        _args: &[String],
    ) -> Result<CaptureAsUser, UserRunRefused> {
        unreachable!("{} was run without the broker", program.display())
    }

    fn run_capture_as_user(
        &self,
        _os_user: &str,
        program: &Path,
        _args: &[String],
    ) -> Result<String, String> {
        unreachable!("{} was run without the broker", program.display())
    }
}

fn current_username() -> String {
    let out = std::process::Command::new("id")
        .arg("-un")
        .output()
        .expect("id -un");
    String::from_utf8(out.stdout)
        .expect("utf8 username")
        .trim()
        .to_string()
}

#[test]
fn brokered_agent_probe_selects_key_holding_openssh_agent_over_absent_first_candidate() {
    // Given a supervised runner reporting `/run/user/1000/openssh_agent` holding an ed25519 key
    let runner = StubUserRunner::returning_stdout(format!(
        "{AGENT_SOCKET_SENTINEL}/run/user/1000/openssh_agent\n\
         {AGENT_KEYS_BEGIN}\n\
         256 SHA256:JfISx02kSjWJevGy/MjUdXCv76HaRM3YkYNvepTyHD8 mantas@rpi-5 (ED25519)\n\
         {AGENT_KEYS_END}\n"
    ));
    let brokered = BrokeredAgentSockets::new(runner);
    let user = current_username();

    // When resolving the socket and probing identities
    let socket = brokered
        .socket_for(&user)
        .expect("brokered socket resolution succeeds");
    let status = brokered.identities(&user);

    // Then the openssh_agent socket and its key are returned
    assert_eq!(socket, Some(PathBuf::from("/run/user/1000/openssh_agent")));
    assert_eq!(status.outcome, ProbeOutcome::Ok);
    assert!(status.reachable);
    assert_eq!(
        status.keys,
        vec![AgentKey {
            key_type: "ED25519".to_string(),
            fingerprint: "SHA256:JfISx02kSjWJevGy/MjUdXCv76HaRM3YkYNvepTyHD8".to_string(),
            comment: "mantas@rpi-5".to_string(),
        }]
    );
}

#[test]
fn brokered_agent_probe_reports_empty_reachable_agent_distinct_from_no_agent() {
    // Given a supervised runner reporting a live socket that holds zero keys
    let runner = StubUserRunner::returning_stdout(format!(
        "{AGENT_SOCKET_SENTINEL}/run/user/1000/openssh_agent\n\
         {AGENT_KEYS_BEGIN}\n\
         {AGENT_KEYS_END}\n"
    ));
    let brokered = BrokeredAgentSockets::new(runner);
    let user = current_username();

    // When resolving the socket and probing identities
    let socket = brokered.socket_for(&user).expect("socket resolves");
    let status = brokered.identities(&user);

    // Then the socket is returned and status is reachable with zero keys
    assert_eq!(socket, Some(PathBuf::from("/run/user/1000/openssh_agent")));
    assert_eq!(status.outcome, ProbeOutcome::Ok);
    assert!(status.reachable);
    assert!(status.keys.is_empty());
}

#[test]
fn brokered_agent_probe_reports_no_agent_when_no_candidate_socket_exists() {
    // Given a supervised runner reporting no candidate socket present
    let runner = StubUserRunner::returning_stdout(format!("{AGENT_NONE_SENTINEL}\n"));
    let brokered = BrokeredAgentSockets::new(runner);
    let user = current_username();

    // When resolving the socket and probing identities
    let socket = brokered.socket_for(&user).expect("lookup succeeds");
    let status = brokered.identities(&user);

    // Then socket is None and status is unreachable (not Failed)
    assert_eq!(socket, None);
    assert_eq!(status.outcome, ProbeOutcome::Ok);
    assert!(!status.reachable);
    assert!(status.keys.is_empty());
}

#[test]
fn brokered_agent_probe_surfaces_broker_refusal_instead_of_fabricating_no_agent() {
    // Given a supervised runner failing because the supervisor refused the request
    let runner = StubUserRunner::failing_with("tddy-supervisor denied spawn");
    let brokered = BrokeredAgentSockets::new(runner);
    let user = current_username();

    // When resolving the socket and probing identities
    let socket_err = brokered
        .socket_for(&user)
        .expect_err("broker refusal must surface as Err");
    let status = brokered.identities(&user);

    // Then both preserve the refusal reason rather than fabricating NoAgent
    assert!(
        socket_err.contains("tddy-supervisor denied spawn"),
        "expected refusal reason, got: {socket_err}"
    );
    assert_eq!(
        status.outcome,
        ProbeOutcome::Failed("tddy-supervisor denied spawn".to_string())
    );
    assert!(!status.reachable);
}
