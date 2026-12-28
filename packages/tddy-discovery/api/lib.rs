//! The interface of `tddy-discovery`: its agent and subagent vocabulary.
//!
//! The [`crate::api`] module holds what a caller of a subagent conversation names and reads
//! without running any of it: the specialized-agent and harness-profile definitions with the
//! parsing of text already read, the OpenAI chat wire types and the tool schemas the loops
//! advertise, the permission / turn / yield / result / replacement / tool-argument values, the
//! `StopReason`, `PromptOutcome`, `SubagentError`, `CodebaseAccess` and `WarmupOptions` values,
//! `normalize_replaced_tools`, and the `SubagentSession`, `TurnCancelling` and
//! `PermissionAnswering` traits.
//!
//! What runs stays out: the turn loops, the OpenAI HTTP client, the codebase scanning, the
//! roster and its registry, the warm-up probes and the provider queue are the implementation's;
//! `tddy-discovery` re-exports this interface at every old path.
//!
//! This file is the crate root of the `tddy_discovery_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
