//! The interface of `tddy-actions`: its action and tool vocabulary.
//!
//! The [`crate::api`] module holds what a caller of an action or a declared tool needs to name:
//! the `spec` types (with `ActionSpec::validate`), `ActionError`, `ActionCatalog`, the
//! session-manifest and build-action fields and their `into_spec` conversions, the `tool`
//! vocabulary (`ToolDef::parse`, `ToolError`, `RunSection` with `render_argv`, `TemplateParams`,
//! `NetworkSection`, `HostPattern::parse`, `ResolvedTool`, `ExtensionOwner`) and the `ToolHost`
//! port, which lives in the contract part `tddy-actions-contract` beside this interface so a
//! library for tests may implement it.
//!
//! What runs stays out: the `ToolRegistry`, the process host, the runtimes and the disk loader are
//! the implementation's, and the built-in tool YAML is embedded there (`tddy_rust_api` has no
//! `compile_data`).
//!
//! This file is the crate root of the `tddy_actions_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
