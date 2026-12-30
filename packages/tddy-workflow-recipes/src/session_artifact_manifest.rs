//! Session artifact manifest — lives in recipes, not in `tddy-core`.
//!
//! The trait is the crate's interface (`api::artifact_manifest`), so a caller reads a manifest
//! without the recipes that write it.

pub use crate::api::artifact_manifest::SessionArtifactManifest;
