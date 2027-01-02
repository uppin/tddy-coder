//! Discovery agent — OpenAI-compatible multi-turn codebase exploration and the specialized
//! subagents built on it.
//!
//! The agent and subagent vocabulary lives in the crate's interface (`tddy_discovery_api`),
//! re-exported here as [`api`] and again inside every module that used to own it; what runs —
//! the turn loops, the OpenAI HTTP client, the codebase scanning, the warm-up probes and the
//! provider queue — stays here. The live roster and the conversation runtime are `tddy-tools`'.

pub use tddy_discovery_api::api;

pub mod agent_def;
pub mod backend;
pub mod discovery;
pub mod harness_profile;
pub mod openai;
/// One model call at a time per provider endpoint — the admission gate a turn passes through
/// before it reaches the model, and the counts that make a wait for one visible.
pub mod provider_queue;
pub mod subagent;
pub mod tools;
pub mod warmup;
