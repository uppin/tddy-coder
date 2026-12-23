//! Acceptance: a child's back channel to its orchestrator survives the orchestrator's daemon
//! restarting under a fresh routing id (n16).
//!
//! A desktop daemon mints its routing id per run (`daemon_instance_id_append_startup_timestamp`,
//! the shipped desktop template), while everything recorded about it that outlives the process —
//! a child's changeset above all — names it by the id that survives its restarts. The room's
//! roster files the restarted daemon under both: its fresh routing id and its durable `host_id`.
//! So a host id a child recorded before the restart must resolve to the routing id the restarted
//! daemon answers under now, and a message the child sent must still arrive.
//!
//! The roster here is the real common-room registry: host-b's daemon routes against
//! `LiveKitEligibleDaemonSource` over a `CommonRoomPeerRegistry` fed host-a's restarted
//! advertisement — the production pairing of durable host id and current routing id. No LiveKit:
//! the forward between the two daemons stays the in-process peers the cross-host suites share.
//!
//! Feature: docs/ft/daemon/project-concept.md § Watching sessions; session messages.

mod support;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_config_minting_a_routing_id_per_run, a_host_relaying_on_roster, a_host_relaying_shaped,
    a_workspace_in, Host, InProcessPeers, TheCommonRoom, THIS_PROJECT,
};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_livekit::livekit_peer_discovery::{
    daemon_metadata_json, CommonRoomPeerRegistry, DaemonAdvertisement, LiveKitEligibleDaemonSource,
};
use tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings;
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{
    ExecToolService as _, ExecuteToolRequest, ExecuteToolResponse,
};
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN};

/// The orchestrator's host, by the id it keeps across its daemon's restarts.
const HOST_A_DURABLE: &str = "host-a";
const HOST_B: &str = "host-b";
const POST_SESSION_MESSAGE: &str = "PostSessionMessage";
const READ_SESSION_MESSAGES: &str = "ReadSessionMessages";

const TIMINGS: WakeTimings = WakeTimings {
    settle: Duration::from_millis(50),
    min_gap: Duration::from_millis(200),
};
/// How soon a relay retries a host that did not take its batch.
const RELAY_RETRY: Duration = Duration::from_millis(50);
/// How long anything relayed is given to arrive.
const ARRIVAL_TIMEOUT: Duration = Duration::from_secs(15);

struct World {
    /// The orchestrator's host, whose restarted daemon answers the common room under the routing
    /// id it minted this run; its durable id is [`HOST_A_DURABLE`].
    a: Host,
    b: Host,
    orchestrator: String,
    child: String,
}

/// The orchestrator on `host-a` — its daemon minting its routing id this run — and the child on
/// `host-b` whose changeset names the orchestrator's **durable** host id, as a start records it.
async fn a_world_after_the_orchestrators_daemon_restarted() -> (World, String) {
    let peers = Arc::new(InProcessPeers::default());
    let a_config = a_config_minting_a_routing_id_per_run(HOST_A_DURABLE);
    let a_routing_id =
        tddy_daemon_livekit::livekit_peer_discovery::local_instance_id_for_config(&a_config);
    let (a, _a_bus) = a_host_relaying_shaped(
        HOST_A_DURABLE,
        &a_routing_id,
        &peers,
        a_config,
        Arc::new(TheCommonRoom),
        TIMINGS,
        RELAY_RETRY,
    );
    let (b, _b_bus) = a_host_relaying_on_roster(
        HOST_B,
        &peers,
        Arc::new(host_bs_roster(&a_routing_id)),
        TIMINGS,
        RELAY_RETRY,
    );
    let orchestrator = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&orchestrator);
    let child = a_workspace_in(&b.daemon, THIS_PROJECT).await;
    records_its_orchestrator(&b, &child, &orchestrator, Some(HOST_A_DURABLE));
    (
        World {
            a,
            b,
            orchestrator,
            child,
        },
        a_routing_id,
    )
}

/// Host-b's roster: the real common-room registry, holding host-a's restarted advertisement —
/// filed under the routing id it answers now and the durable host id it keeps across restarts.
fn host_bs_roster(a_routing_id: &str) -> LiveKitEligibleDaemonSource {
    let registry = Arc::new(CommonRoomPeerRegistry::new());
    registry.sync_from_participant_fields(
        vec![(
            a_routing_id.to_string(),
            daemon_metadata_json(&an_advertisement(a_routing_id), HOST_A_DURABLE)
                .expect("the advertisement is JSON"),
        )],
        HOST_B,
    );
    LiveKitEligibleDaemonSource::new(
        Arc::new(a_config_for(HOST_B)),
        Arc::clone(&registry),
        Arc::new(tokio::sync::RwLock::new(None)),
    )
}

/// Host-a's advertisement as the restarted daemon publishes it: the routing id it answers under.
fn an_advertisement(routing_id: &str) -> DaemonAdvertisement {
    DaemonAdvertisement {
        instance_id: routing_id.to_string(),
        label: "host-a".to_string(),
        repos_base_path: String::new(),
        max_attachment_bytes: 0,
        sandboxed_codebase: None,
        signing_key_id: String::new(),
        signing_public_key: String::new(),
    }
}

fn a_config_for(instance_id: &str) -> tddy_daemon_kernel::config::DaemonConfig {
    let mut config = test_config();
    config.daemon_instance_id = Some(instance_id.to_string());
    config
}

fn session_dir(host: &Host, session_id: &str) -> PathBuf {
    unified_session_dir_path(host.sessions.path(), session_id)
}

/// `started`'s changeset names `orchestrator` — on `orchestrator_host`, or this host for `None` —
/// as the session that started it, as a start does.
fn records_its_orchestrator(
    host: &Host,
    started: &str,
    orchestrator: &str,
    orchestrator_host: Option<&str>,
) {
    let dir = session_dir(host, started);
    let mut changeset = tddy_core::read_changeset(&dir).unwrap_or_default();
    changeset.orchestrator_session_id = Some(orchestrator.to_string());
    changeset.orchestrator_daemon_instance_id = orchestrator_host.map(str::to_string);
    tddy_core::write_changeset(&dir, &changeset).unwrap();
}

async fn call_on(host: &Host, caller: &str, tool: &str, args: Value) -> ExecuteToolResponse {
    host.daemon
        .execute_tool(Request::direct(ExecuteToolRequest {
            session_token: TEST_TOKEN.to_string(),
            session_id: caller.to_string(),
            tool_name: tool.to_string(),
            args_json: args.to_string(),
            daemon_instance_id: String::new(),
            conversation_id: String::new(),
        }))
        .await
        .expect("the exec-tool call is served")
        .into_inner()
}

fn accepted(answer: ExecuteToolResponse, what: &str) -> Value {
    assert!(
        !answer.is_error,
        "{what} was refused: {}",
        answer.error_message
    );
    serde_json::from_str(&answer.result_json).expect("the answer is JSON")
}

impl World {
    /// The child, on `host-b`, sends `to` the message `text` (`tddy-tools send`).
    async fn the_child_posts(&self, to: &str, text: &str) -> ExecuteToolResponse {
        call_on(
            &self.b,
            &self.child,
            POST_SESSION_MESSAGE,
            json!({ "to_session_id": to, "text": text }),
        )
        .await
    }

    /// What `reader` reads of its messages on `host`, waiting until at least `count` arrived.
    async fn reads_messages(&self, host: &Host, reader: &str, count: usize) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + ARRIVAL_TIMEOUT;
        let mut read = Vec::new();
        loop {
            let answer = accepted(
                call_on(host, reader, READ_SESSION_MESSAGES, json!({})).await,
                READ_SESSION_MESSAGES,
            );
            read.extend(answer["messages"].as_array().cloned().unwrap_or_default());
            if read.len() >= count {
                return read;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "only {} of {count} messages reached {reader}: {read:#?}",
                read.len()
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_message_a_child_sends_its_orchestrator_arrives_after_the_orchestrators_daemon_restarted()
{
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the orchestrator on host-a — whose daemon now answers the room under the fresh
    // routing id it minted on restart — and the child on host-b naming host-a durably
    let (world, _a_routing_id) = a_world_after_the_orchestrators_daemon_restarted().await;

    // When the child sends its orchestrator a message, naming no host
    let sent = world
        .the_child_posts(&world.orchestrator, "Done while you were away.")
        .await;

    // Then the send is taken, and the message reaches the orchestrator on its own host
    assert!(
        !sent.is_error,
        "the send was refused: {}",
        sent.error_message
    );
    let read = world.reads_messages(&world.a, &world.orchestrator, 1).await;
    assert_eq!(
        read.iter()
            .map(|m| (m["from_session_id"].clone(), m["text"].clone(),))
            .collect::<Vec<_>>(),
        vec![(json!(world.child), json!("Done while you were away."))]
    );
}
