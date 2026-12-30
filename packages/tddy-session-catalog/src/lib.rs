//! Per-session SQLite catalog: the single source of truth for what is listable in a session.
//!
//! Unifies two entry kinds into one indexed store at `<session_dir>/catalog.db`:
//! - **action manifests** (the YAML actions of [`tddy_session_store_api::api::session_actions`]), and
//! - **build targets** ("tddy targets"), auto-discovered from `BUILD.yaml` and supplied through the
//!   [`provider::BuildCatalogProvider`] port (so this crate needs no dependency on `tddy-build`).
//!
//! Each entry is stored as a JSON blob; a projected `package` column serves the first index
//! ("list targets per package"). Population runs as a task on worktree-open, and the first
//! list query blocks until that populate task is terminal.
//!
//! Feature: `docs/ft/coder/session-catalog.md`.

// The interface: the `tddy_session_catalog_api` crate, built from the `api/` directory beside this
// one. Its names stay reachable at the paths they had.
pub use tddy_session_catalog_api::api;

pub mod entry;
pub mod error;
pub mod populate;
pub mod provider;
pub mod read;
pub mod store;

pub use entry::{
    project_package, BuildTargetCatalogEntry, CatalogCapabilities, CatalogEntry, CatalogEntryKind,
};
pub use error::CatalogError;
pub use populate::PopulateCatalogTask;
pub use provider::{build_catalog_provider, register_build_catalog_provider, BuildCatalogProvider};
pub use read::{session_catalog_on, CatalogSources, SessionCatalog, SqliteSessionCatalogs};
pub use store::{list_build_targets, list_build_targets_for_package, BuildTargetSummary};
