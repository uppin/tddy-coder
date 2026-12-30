//! A supervised clone's SSH settings need no supervisor configuration: the supervisor's one env rule
//! passes them whole.
//!
//! Feature docs: docs/ft/supervisor/1-WIP/PRD-2026-11-07-supervisor-agent-agnostic.md

use std::collections::BTreeMap;

use tddy_spawn::clone_env::CloneSshEnv;
use tddy_supervisor::policy::{resolve_spawn_env, SpawnKind};

fn an_ssh_clone_env() -> BTreeMap<String, String> {
    CloneSshEnv::new(
        "/opt/tddy/bin/tddy-askpass",
        "http://127.0.0.1:8899",
        "one-clone-token",
    )
    .agent_socket("/run/user/1000/ssh-agent.sock")
    .into_env()
    .into_iter()
    .collect()
}

#[test]
fn an_ssh_clone_needs_no_supervisor_env_configuration() {
    // Given every variable an SSH clone with a passphrase prompt sets
    let env = an_ssh_clone_env();

    // When the supervisor's one env rule resolves it for a streamed spawn — no allow-list anywhere
    let resolved = resolve_spawn_env(SpawnKind::Streamed, &env);

    // Then it passes whole
    assert_eq!(resolved.map(|resolved| resolved.variables), Ok(env));
}
