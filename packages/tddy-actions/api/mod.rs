//! The action vocabulary of `tddy-actions`, and the port that runs one.
//!
//! An **action** ([`spec::ActionSpec`]) is one invocation of an executable: data, with its errors
//! and the conversions into it. [`runtime::ActionRuntime`] is what runs one, implemented by
//! `tddy-actions`. What an executable *is* (a declared tool) is the library `tddy-actions-tools`.

pub mod catalog;
pub mod convert;
pub mod error;
pub mod result_kind;
pub mod runtime;
pub mod spec;

pub use catalog::ActionCatalog;
pub use convert::{
    action_spec_from_session_manifest, build_action_fields_to_spec, BuildActionFields,
    SessionManifestFields,
};
pub use error::ActionError;
pub use result_kind::apply_result_kind;
pub use runtime::ActionRuntime;
pub use spec::{
    ActionInput, ActionOutput, ActionSpec, ChannelMode, OutputKind, PipelineSpec, PipelineStage,
    SandboxRequest, SessionActionExtras,
};
