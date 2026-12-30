//! Per-conversation token accounting that names no coding agent.
//!
//! An agent's spec declares where its usage lives and how to read it — a [`UsageSection`] under
//! `extensions.coding_agent.usage` — and this crate evaluates any such binding over the files the
//! agent writes: path templates locate a conversation's files and its children's, a record filter
//! and field mapping read each line, and an aggregation folds them into one
//! [`ConversationRecord`] per conversation. Which agent wrote the files is data the caller passes
//! in; nothing here knows one agent from another.
//!
//! The binding model and the [`UsageAccounting`] port are the crate's interface (`api/`), which
//! [`FileUsage`] implements. The files a session keeps about its conversations are read and written
//! by `tddy-usage-records`.
//!
//! Feature: docs/ft/coder/session-token-accounting.md

mod file_usage;
mod gather;
mod jsonl;
mod sqlite;
pub mod token_accounting;
mod tree;

pub use file_usage::{gather_session_usage_for_on, FileUsage};
pub use gather::{account_on, gather_session_usage_on, merge_sources};
pub use tddy_usage_api::api::{
    Aggregate, ChildrenBy, ChildrenSpec, ConversationRecord, CounterExpr, CounterMap, FieldEq,
    FieldPath, IdentitySpec, JsonlSource, MainMatch, MainSpec, NameSpec, PathTemplate, RecordSpec,
    RootMatch, SqliteSource, TemplateError, UsageAccounting, UsageContext, UsageSection,
    UsageSource, FILE_VARIABLES, MAIN_VARIABLES,
};
