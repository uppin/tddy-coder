//! The environment a clone is planned with, as a value: what a facilitator clone gets.
//!
//! The SSH environment itself is pinned where the ssh process really runs
//! (`clone_askpass_acceptance.rs`), and the settled batch-mode environment in the planner's own
//! tests.
//!
//! Feature: docs/ft/daemon/clone-ssh-passphrase.md

use std::collections::BTreeMap;

use tddy_agent_launch::clone_ssh_env::ClonePlan;

fn environment_of(plan: ClonePlan) -> BTreeMap<String, String> {
    plan.environment()
}

#[test]
fn a_facilitator_clone_runs_with_only_its_transport_shim() {
    let plan = ClonePlan::Facilitator {
        ssh_command: "tddy-remote-git-repo --daemon-url http://d --session-token t".to_string(),
    };

    let env = environment_of(plan);

    assert_eq!(
        env,
        BTreeMap::from([(
            "GIT_SSH_COMMAND".to_string(),
            "tddy-remote-git-repo --daemon-url http://d --session-token t".to_string()
        )])
    );
}
