//! Discovery agent — OpenAI-compatible multi-turn codebase exploration, the specialized
//! subagents built on it, and the session-scoped runtime that keeps track of both.
//!
//! The agent and subagent vocabulary lives in the crate's interface (`tddy_discovery_api`),
//! re-exported here as [`api`] and again inside every module that used to own it; what runs —
//! the turn loops, the OpenAI HTTP client, the codebase scanning, the roster, the warm-up probes
//! and the provider queue — stays here.

pub use tddy_discovery_api::api;

pub mod agent_def;
pub mod backend;
pub mod discovery;
pub mod harness_profile;
pub mod openai;
/// The live roster of agents attached to a session: what the daemon says is attached, what those
/// agents have taken over, and the conversation RPCs that reach the ones this process cannot run.
pub mod roster;
pub mod subagent;
/// Every conversation a session has open with a subagent, and what each has spent.
pub mod subagent_runtime;
pub mod tools;
pub mod warmup;
