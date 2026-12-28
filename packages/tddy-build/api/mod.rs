//! What a build plugin needs without the engine: the [`BuildPlugin`] trait and its
//! [`LowerContext`], the [`PluginRegistry`], the target metadata resolution, the open
//! `BUILD.yaml` manifest types, the [`BuildError`] every lowering reports through, and
//! the helpers that turn declared `srcs`/`outputs` into protocol types.
//!
//! The engine itself — discovery over disk, the action graph, the executor and the
//! content-addressed cache — stays in the implementation
//! ([`tddy_build`]); the plugins depend on this interface only.

pub mod capabilities;
pub mod error;
pub mod io;
pub mod manifest;
pub mod plugin;

// The build protocol (the contract part that owns the build script): the generated
// proto types (`BuildAction`, `FileSet`, `OutputDecl`, the cache types) every lowered
// action is written in.
pub use tddy_build_proto::proto;

pub use proto::{
    ActionCacheEntry, ActionType, BuildAction, FileFingerprint, FileSet, OutputDecl, OutputKind,
};

pub use capabilities::{resolve_target_metadata, BuildMode, ResolvedMeta};
pub use error::BuildError;
pub use io::{outputs_to_decls, srcs_to_inputs, OutputSpec};
pub use manifest::{
    load_build_manifest, BuildManifest, BuildTarget, TargetCapabilities, TargetConfig,
};
pub use plugin::{BuildPlugin, LowerContext, PluginRegistry};
