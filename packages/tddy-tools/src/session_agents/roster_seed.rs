//! The roster a spawning daemon already read, handed to the agent it spawns so the agent's first
//! `tools/list` is right before any stream has delivered a frame.
//!
//! The codec itself lives in the library part `tddy-discovery-roster-seed`, generic over
//! `prost::Message` (a library may not depend on an interface, and the roster messages live in
//! `tddy-service-interface`). What stays here is the `SessionAgentRoster` spelling of it, and the
//! one wrapper that reads the environment.
//!
//! Distinct from `TDDY_SUBAGENTS_JSON` on purpose. That variable carries **defs** — endpoint,
//! model, credential — and a seeded def is what this process runs an agent's turn loop from
//! in-process (`LiveAgentRoster::local_def_for`). A host-run agent's conversations go through the
//! daemon, and its host may not reach the model at all, so seeding it with defs would reroute
//! them and export a credential into its environment. What it lacks is only the roster's
//! **entries** — who is attached, and what each took over — which is exactly a
//! `SessionAgentRoster` snapshot, applied the way a stream frame is.

use tddy_agent_backend_spawn_env::env_non_empty;
use tddy_service_interface::proto::session_agents_svc::SessionAgentRoster;

pub use tddy_discovery_roster_seed::{roster_seed_env, roster_seed_from_value, ROSTER_SEED_ENV};

/// The roster the spawn handed over, or `None` when it handed none.
///
/// A value that is set and does not decode is an error, never "no seed": the daemon that spawned
/// this process read a roster and meant it to be in force from the first answer, and silently
/// starting without it is the failure this seed exists to remove.
pub fn roster_seed_from_env() -> Result<Option<SessionAgentRoster>, String> {
    env_non_empty(ROSTER_SEED_ENV)
        .map(|value| roster_seed_from_value(&value))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_service_interface::proto::session_agents_svc::SessionAgentEntry;

    fn a_roster() -> SessionAgentRoster {
        SessionAgentRoster {
            rev: 3,
            agents: vec![SessionAgentEntry {
                agent_id: "Gemma Local Coder@a-daemon".to_string(),
                replaces: vec!["Grep".to_string()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_roster_survives_the_trip_through_its_env_value() {
        let (key, value) = roster_seed_env(&a_roster());
        assert_eq!(key, ROSTER_SEED_ENV);
        assert_eq!(roster_seed_from_value(&value), Ok(a_roster()));
    }
}
