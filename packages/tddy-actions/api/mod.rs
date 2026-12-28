//! The action and tool vocabulary of `tddy-actions`.
//!
//! An **action** ([`spec::ActionSpec`]) is one invocation of an executable; a **tool**
//! ([`tool::ToolDef`]) is what an executable is — how its binary is found on a host, which other
//! tools it depends on, and which host paths it needs. Both are data: this module holds their
//! types, their errors and the rendering of a tool's argv template, and nothing that runs.

pub mod catalog;
pub mod convert;
pub mod error;
pub mod spec;
pub mod tool;

pub use catalog::ActionCatalog;
pub use convert::{
    action_spec_from_session_manifest, build_action_fields_to_spec, BuildActionFields,
    SessionManifestFields,
};
pub use error::ActionError;
pub use spec::{
    ActionInput, ActionOutput, ActionSpec, ChannelMode, OutputKind, PipelineSpec, PipelineStage,
    SandboxRequest, SessionActionExtras,
};
