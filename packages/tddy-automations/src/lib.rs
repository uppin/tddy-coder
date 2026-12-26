//! Automations: a **trigger** and an **action**, kept per project on this host and run by the daemon
//! (`#automations` 2/4).
//!
//! - [`model`] — what an automation is, and its run state.
//! - [`schedule`] — when a time trigger runs next.
//! - [`store`] — the automations of every project on this host, persisted per project at
//!   `<data dir>/projects/<project_id>/automations.json`.
//! - [`engine`] — runs what is due, holds a delivery for a busy target until it becomes idle.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

#![allow(unexpected_cfgs)]

#[cfg(not(tddy_bazel_api))]
#[path = "../api/mod.rs"]
pub mod api;

pub use api::{limits, model};
#[cfg(tddy_bazel_api)]
pub use tddy_automations_api::api;

pub mod engine;
pub mod error;
pub mod schedule;
pub mod store;

pub use engine::{
    AutomationEngine, AutomationPorts, SessionEvent, TargetState, NO_LIFECYCLE_ACTIONS,
};
pub use error::AutomationError;
pub use model::{
    Action, ArmedRun, Automation, AutomationPatch, NewAutomation, PendingRun, ProjectScope,
    RunOutcome, RunRecord, RunState, SkipReason, Trigger,
};
pub use store::AutomationStore;
