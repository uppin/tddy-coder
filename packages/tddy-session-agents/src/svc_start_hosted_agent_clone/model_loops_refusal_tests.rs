//! A host with no model loops refuses a model agent's conversation by name, before it cuts a
//! worktree for it.
//!
//! In memory: the roster of the clone pre-check tests, which installs neither model loops nor a
//! conversation worktree source.

use std::path::Path;
use std::sync::Arc;

use tddy_changeset_api::api::session_agent::{
    AgentKindRecord, AgentPlacementRecord, SessionAgentRecord,
};
use tddy_rpc::Code;

use crate::svc_provision_agent_clone::clone_host_precheck_tests::a_roster_with_no_common_room;

const AN_AGENT: &str = "explorer";

fn a_clone_placed_model_agent() -> SessionAgentRecord {
    SessionAgentRecord {
        agent_id: format!("{AN_AGENT}@this-daemon"),
        name: AN_AGENT.to_string(),
        daemon_instance_id: "this-daemon".to_string(),
        label: None,
        model: "stub-model".to_string(),
        replaces: Vec::new(),
        tools: Vec::new(),
        codebase_session_id: None,
        kind: AgentKindRecord::Model,
        harness: None,
        placement: AgentPlacementRecord::Clone,
    }
}

const DATA_DIR: &str = "/data";

/// A filesystem holding, under the data directory, the def the record names.
fn a_filesystem_with_the_agents_def() -> Arc<dyn tddy_fs_contract::Fs> {
    let fs = tddy_fs_testing::mem_fs();
    let agents = Path::new(DATA_DIR).join("agents");
    fs.create_dir_all(&agents).expect("agents dir");
    fs.write(
        &agents.join(format!("{AN_AGENT}.yaml")),
        format!("name: {AN_AGENT}\nmodel: stub-model\nbase_url: http://127.0.0.1:9\n").as_bytes(),
    )
    .expect("agent def");
    fs
}

#[tokio::test]
async fn a_model_agent_is_refused_by_name_before_any_worktree_is_asked_for() {
    // Given a host that installs no model loops, and no conversation worktree source either
    let mut roster = a_roster_with_no_common_room();
    roster.fs = a_filesystem_with_the_agents_def();
    roster.tddy_data_dir = DATA_DIR.into();
    roster.user_resolver = Arc::new(|_| Some("a-caller".to_string()));

    // When a conversation with a clone-placed model agent is opened
    let refusal = roster
        .open_local_agent_session(
            "a-session",
            "a-conversation",
            Path::new("/nonexistent"),
            &a_clone_placed_model_agent(),
            "a-token",
            None,
        )
        .await
        .err()
        .expect("a host with no model loops refuses the open");

    // Then it names the model loops: the worktree source, also missing, was never asked for
    assert_eq!(refusal.code(), Code::FailedPrecondition);
    assert_eq!(
        refusal.message(),
        "this host has no model loops installed, so a conversation with a model agent cannot be \
         opened"
    );
}
