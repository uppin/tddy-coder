//! Unified action spec and runtime for tddy tools.
//!
//! Every tool (Claude CLI, Bash, tddy-coder, build actions, session actions) is described
//! by an [`ActionSpec`] and executed via [`ProcessRuntime`], producing a task handle.
//!
//! The action vocabulary — the `spec` types, `ActionError`, `ActionCatalog`, the session-manifest
//! and build-action fields, `apply_result_kind` and the `ActionRuntime` port — is the interface,
//! built from the `api/` directory beside this file (`tddy_actions_api`). Declared tools are the
//! library `tddy-actions-tools`; what stays of them here is the process adapter of the tool-host
//! port ([`tool::ProcessToolHost`]).

pub mod pipeline;
pub mod process_runtime;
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
