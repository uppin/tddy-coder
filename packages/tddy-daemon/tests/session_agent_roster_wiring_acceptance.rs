//! The session host a daemon builds reads its agent roster over the coding agents the daemon
//! loaded: a coding agent's row carries the `transport` and `permission_policy` its spec declares.
//!
//! Feature: `docs/ft/daemon/session-agent-roster.md` § Transport and permission policy. A roster
//! built over no coding agents answers the same rows with both fields empty and refuses nothing, so
//! only a build of the real daemon shows which registry its roster was given.

use std::path::Path;

use pretty_assertions::assert_eq;
use prost::Message;
use tddy_daemon::config::DaemonConfig;
use tddy_daemon::runtime::{self, RuntimeOptions};
use tddy_rpc::{MultiRpcService, RequestMetadata, RequestTransport, RpcBridge, RpcMessage};
use tddy_service::proto::auth::{
    ExchangeCodeRequest, ExchangeCodeResponse, GetAuthUrlRequest, GetAuthUrlResponse,
};
use tddy_service::proto::session_agents_svc::{ListSessionAgentsRequest, SessionAgentRoster};
use tempfile::TempDir;
use tokio::net::TcpListener;

const THE_STUB_USER: &str = "testuser";
const THE_STUB_USERS_CODE: &str = "testuser-code";
const SESSION: &str = "session-with-coding-agents";

#[tokio::test]
async fn a_daemons_roster_rows_carry_the_transport_and_policy_of_their_coding_agents_specs() {
    // Given a daemon holding a session with three built-in coding agents attached, one of each
    // transport and policy
    let daemon =
        a_daemon_holding_a_session_with_coding_agents(&["claude-acp", "claude", "cursor"]).await;
    let token = daemon.a_login().await;

    // When the session's agents are listed
    let roster = daemon.list_session_agents(&token).await;

    // Then every row says how its agent's turns run and who answers its permission prompts
    assert_eq!(
        transports_and_policies_of(&roster),
        vec![
            ("claude-acp", "acp", "asks_caller"),
            ("claude", "headless", "asks_caller"),
            (
                "cursor",
                "headless",
                "fixed: read-only; the CLI cannot ask mid-turn"
            ),
        ]
    );
}

/// `(harness, transport, permission_policy)` of each row, in roster order.
fn transports_and_policies_of(roster: &SessionAgentRoster) -> Vec<(&str, &str, &str)> {
    roster
        .agents
        .iter()
        .map(|agent| {
            (
                agent.harness.as_str(),
                agent.transport.as_str(),
                agent.permission_policy.as_str(),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The daemon under test

/// A daemon assembled by `runtime::build`, and its RPC roster.
struct ADaemon {
    rpc: RpcBridge<MultiRpcService>,
    _dir: TempDir,
}

/// A stub-GitHub daemon whose data directory holds [`SESSION`], recorded with one attached coding
/// agent per harness of `harnesses`.
async fn a_daemon_holding_a_session_with_coding_agents(harnesses: &[&str]) -> ADaemon {
    let dir = tempfile::tempdir().expect("a temporary directory");
    record_a_session_with_coding_agents(dir.path(), harnesses);
    let runtime = runtime::build(
        a_stub_config_in(dir.path()).await,
        RuntimeOptions::for_binary(tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker),
    )
    .await
    .expect("the daemon runtime builds");
    ADaemon {
        rpc: RpcBridge::new(MultiRpcService::new(runtime.entries)),
        _dir: dir,
    }
}

impl ADaemon {
    /// Sign [`THE_STUB_USER`] in through the stub's redirect flow; returns the session token.
    async fn a_login(&self) -> String {
        let url: GetAuthUrlResponse = self
            .call("auth.AuthService", "GetAuthUrl", GetAuthUrlRequest {})
            .await;
        let exchanged: ExchangeCodeResponse = self
            .call(
                "auth.AuthService",
                "ExchangeCode",
                ExchangeCodeRequest {
                    code: THE_STUB_USERS_CODE.to_string(),
                    state: url.state,
                },
            )
            .await;
        exchanged.session_token
    }

    async fn list_session_agents(&self, session_token: &str) -> SessionAgentRoster {
        self.call(
            "session_agents.SessionAgentService",
            "ListSessionAgents",
            ListSessionAgentsRequest {
                session_token: session_token.to_string(),
                session_id: SESSION.to_string(),
                daemon_instance_id: String::new(),
            },
        )
        .await
    }

    async fn call<Req: Message, Res: Message + Default>(
        &self,
        service: &str,
        method: &str,
        request: Req,
    ) -> Res {
        let message = RpcMessage::new(
            request.encode_to_vec(),
            RequestMetadata::over(RequestTransport::InProcess),
        );
        let answer = self
            .rpc
            .handle_messages(service, method, &[message])
            .await
            .unwrap_or_else(|status| panic!("{service}/{method} was refused: {status:?}"));
        let tddy_rpc::ResponseBody::Complete(mut chunks) = answer else {
            panic!("{service}/{method} is unary");
        };
        Res::decode(&chunks.remove(0)[..]).expect("a unary response decodes")
    }
}

/// The record a session with attached coding agents has under `data_dir`, as attaching them leaves
/// it.
fn record_a_session_with_coding_agents(data_dir: &Path, harnesses: &[&str]) {
    let session_dir = data_dir.join("sessions").join(SESSION);
    std::fs::create_dir_all(&session_dir).expect("the session dir is created");
    let agents: String = harnesses
        .iter()
        .map(|harness| {
            format!(
                "  - agent_id: {harness}@this-host\n    name: {harness}\n    \
                 daemon_instance_id: this-host\n    kind: coding_agent\n    harness: {harness}\n"
            )
        })
        .collect();
    std::fs::write(
        session_dir.join(".session.yaml"),
        format!(
            "session_id: {SESSION}\nproject_id: a-project\n\
             created_at: 2027-01-01T00:00:00Z\nupdated_at: 2027-01-01T00:00:00Z\n\
             status: active\nsession_type: claude-cli\nagents_rev: 1\nagents:\n{agents}"
        ),
    )
    .expect("the session metadata is written");
}

/// Stub GitHub knowing [`THE_STUB_USER`] by [`THE_STUB_USERS_CODE`], a `users:` row for them, and
/// `data_dir` as the daemon's own.
async fn a_stub_config_in(data_dir: &Path) -> DaemonConfig {
    let yaml = format!(
        "listen:\n  web_port: {port}\n  web_host: 127.0.0.1\n\
         tddy_data_dir: \"{data_dir}\"\n\
         github:\n  stub: true\n  stub_codes: \"{THE_STUB_USERS_CODE}:{THE_STUB_USER}\"\n\
         users:\n  - github_user: {THE_STUB_USER}\n    os_user: {THE_STUB_USER}\n",
        port = a_free_tcp_port().await,
        data_dir = data_dir.display(),
    );
    serde_yaml::from_str(&yaml).expect("the config fixture parses")
}

/// A port that is free at this moment, so nothing in the fixture competes for a fixed one.
async fn a_free_tcp_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("no loopback port was available")
        .local_addr()
        .expect("the bound listener has no address")
        .port()
}
