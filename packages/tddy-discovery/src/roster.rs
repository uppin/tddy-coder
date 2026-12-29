//! The in-jail registry that follows the session's live agent roster.
//!
//! Moved here from `tddy-tools` by `#unbundle` node 5, and this crate is the right home because it
//! already owns every type the registry manipulates — [`crate::subagent`]'s session traits,
//! [`crate::agent_def::SpecializedAgentDef`] and [`crate::openai::TokenUsage`]. What lived in
//! `tddy-tools` was a *stateful layer over this crate's traits* that happened to be compiled into
//! a binary. `tddy-tools` reaches it as `tddy_tools::session_agents`, the path it was reached by
//! while it lived there.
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
mod link;
mod registry;
mod roster_seed;
mod seed;
mod stream;

pub use conversation::{
    AgentConversationLink, RemoteAgentSession, RemoteConversationHandle, NO_TRANSPORT,
};
pub use link::{install_facilitating_daemon, FacilitatingDaemonAlreadyInstalled};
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
