//! tddy-build: Bazel-inspired, content-addressed build system — a generic engine
//! plus a wiring point for build plugins.
//!
//! `BUILD.yaml` manifests deserialize into the open serde schema in [`manifest`].
//! Each target's `config.type` selects a built-in structural type ([`builtin`]) or a
//! registered [`plugin::BuildPlugin`], which lowers it (see [`lower`]) to
//! [`proto::BuildAction`]s that form a global DAG ([`graph`]), executed wave-by-wave
//! ([`executor`]) with a content-addressed action cache ([`cache`]). `BuildAction`
//! and the cache types remain proto — the stable engine↔plugin contract, owned by the
//! contract part `tddy-build-proto`.
//!
//! The crate has no knowledge of any specific ecosystem target type (those live in plugin
//! crates) and no sandbox dependency: hermetic actions run through the [`ActionSandbox`] port.
//!
//! Its callers reach the engine through the [`engine::BuildEngine`] port (the interface,
//! `tddy_build_api::api::engine`), implemented here by [`engine::TddyBuildEngine`] and injected
//! by the binaries that run builds.

// The interface: the `tddy_build_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it, so `tddy_build::api::Type` is
// the same type for every caller.
pub use tddy_build_api::api;

pub mod action_convert;
pub mod builtin;
pub mod cache;
pub mod capabilities;
pub mod discovery;
pub mod engine;
pub mod error;
pub mod executor;
pub mod graph;
pub mod io;
pub mod lower;
pub mod manifest;
pub mod plugin;
pub mod service;

pub use capabilities::{resolve_target_metadata, BuildMode, ResolvedMeta};
pub use engine::TddyBuildEngine;
pub use error::BuildError;
pub use io::{outputs_to_decls, srcs_to_inputs, OutputSpec};
pub use manifest::{
    load_build_manifest, BuildManifest, BuildTarget, TargetCapabilities, TargetConfig,
};
pub use plugin::{BuildPlugin, LowerContext, PluginRegistry};
pub use tddy_build_api::api::{
    ActionOutcome, ActionSandbox, BuildEngine, BuildListQuery, BuildRequest, BuildTargetLister,
};

// The build protocol: the generated proto types, from the contract part that owns the
// build script (`tddy-build-proto`).
pub use tddy_build_proto::proto;

pub use proto::{
    ActionCacheEntry, ActionType, BuildAction, FileFingerprint, FileSet, OutputDecl, OutputKind,
};
