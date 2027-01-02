//! The in-jail registry that follows the session's live agent roster.
//!
//! It is this crate's: `tddy-tools` is its only user, and every type it manipulates is in an
//! interface — [`tddy_discovery_api::api::subagent`]'s session traits,
//! [`tddy_discovery_api::api::agent_def::SpecializedAgentDef`] and
//! [`tddy_discovery_api::api::openai::TokenUsage`]. The way to the facilitating daemon is the
//! session tool client the program installs ([`crate::session_ports`]), so the roster stream and
//! the conversation RPCs reach the same daemon over the same transport.
//!
//! See docs/ft/daemon/session-agent-roster.md § Invoking an agent and § The roster stream.
//!
//! `tddy-tools --mcp` used to build its subagent registry from `TDDY_SUBAGENTS_JSON` — an env var
//! fixed when the jail was spawned. An agent attached at minute forty was therefore uncallable
//! until the session restarted, and one detached stayed callable forever. The registry now follows
//! `StreamSessionAgents`, and the env var is demoted to the **seed** that covers the window between
//! spawn and the first frame.
//!
//! Two properties are what this module exists for, and both are about *silent* disagreement rather
//! than staleness:
//!
//! - a frame **replaces** the registry rather than merging into it, so an agent the daemon stopped
//!   listing stops being callable here too;
//! - a registry that can no longer be kept current **refuses**, because one frozen at its last
//!   known roster answers for detached agents and refuses attached ones without saying so.
//!
//! With one bound on the second: a withdrawal never outlives the reachability of its replacement.
//! A roster that was current and went stale still withdraws the tools its agents took over — those
//! agents were real — but one that never received a frame at all withdraws nothing, because there
//! it would take a tool away and offer nothing in its place ([`RosterCurrency`]).
//!
//! The module is split three ways, by what each part is answerable for: [`registry`] holds what the
//! roster currently says and what it permits, [`seed`] holds what the spawn environment claimed
//! before the first frame, and [`stream`] holds the subscription that replaces the one with the
//! other.

mod conversation;
mod registry;
mod roster_seed;
mod seed;
mod stream;

pub use conversation::{
    AgentConversationLink, RemoteAgentSession, RemoteConversationHandle, NO_TRANSPORT,
};
pub use registry::{
    AddressableAgent, AgentStatus, CatalogVisibility, ConversationState, ConversationSummary,
    LiveAgentRoster, RosterError, RosterStatusReport, Takeover, WithdrawnExecTools,
};
pub use roster_seed::{
    roster_seed_env, roster_seed_from_env, roster_seed_from_value, ROSTER_SEED_ENV,
};
pub use seed::{seed_subagents_or_report, session_agent_roster, subagents_from_env};
pub use stream::{
    decide_roster_subscription, follow_session_agent_roster, ReconnectPacing, RosterMutability,
    RosterStreamOutcome, PASS_LONG_ENOUGH_TO_BE_SERVICE, STATIC_ROSTER_ENV,
};
