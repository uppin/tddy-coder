//! Unified action spec and runtime for tddy tools.
//!
//! Every tool (Claude CLI, Bash, tddy-coder, build actions, session actions) is described
//! by an [`ActionSpec`] and executed via [`ActionRuntime`], producing a [`tddy_task::TaskHandle`].
//!
//! The action and tool vocabulary — the `spec` types, `ActionError`, `ActionCatalog`, the
//! session-manifest and build-action fields, and the `tool` module's definitions, errors,
//! sections and argv rendering — is the interface, built from the `api/` directory beside this
//! file (`tddy_actions_api`), with the `ToolHost` port in the contract part
//! `tddy-actions-contract`. The implementation depends on both and re-exports them, so a caller
//! of this crate keeps one path.

pub mod pipeline;
pub mod process_runtime;
pub mod result_kind;
pub mod tool;

// The interface: the `tddy_actions_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use tddy_actions_api::api;

pub use api::{
    action_spec_from_session_manifest, build_action_fields_to_spec, ActionCatalog, ActionError,
    ActionInput, ActionOutput, ActionSpec, BuildActionFields, ChannelMode, OutputKind,
    PipelineSpec, PipelineStage, SandboxRequest, SessionActionExtras, SessionManifestFields,
};
pub use pipeline::PipelineRuntime;
pub use process_runtime::ProcessRuntime;
pub use result_kind::apply_result_kind;
