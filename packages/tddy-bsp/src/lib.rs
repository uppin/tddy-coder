//! tddy-bsp: the BSP-shaped build server.
//!
//! Owns the build-target surface extracted out of `tddy-coder`:
//! - [`service::BspServiceImpl`] — the `bsp.BspService` RPC implementation (enumerate targets,
//!   sources/output paths, reload, compile/test/run) served over the workspace's protobuf/Connect +
//!   LiveKit transports.
//! - [`provider`] — the enriched [`tddy_session_catalog_api::api::BuildCatalogProvider`] that projects
//!   `BUILD.yaml` targets (capabilities/tags/languages/sources/outputs/deps) into the per-session
//!   catalog.
//!
//! The build-plugin registry (`tddy-build` knows no target types) is handed in by the program's
//! wiring, beside the engine; it serves both source/output derivation and compile/test/run.
//! - [`build_cli`] — the `tddy-tools build` / `build-list` dispatch, which runs the engine the
//!   binary's wiring resolves.
//!
//! `tddy-coder` and the daemon depend on this crate, register the provider on worktree-open, and mount
//! the service. Feature: `docs/ft/coder/bsp-build-server.md`.

pub mod bsp_service;
pub mod build_cli;
pub mod provider;
pub mod service;

pub use provider::build_catalog_provider;
pub use service::{BspServiceDeps, BspServiceImpl};

/// The `bsp.BspService` entry the daemon's wiring layer registers.
///
/// `#unbundle` node 3 moved this service out of `tddy-daemon` and into the crate that already owns
/// the BSP implementation. The plugin `registry` is injected beside the engine.
///
/// The resolver stays injected: resolving a `(session_token, session_id)` to a worktree needs
/// the daemon's token/user/sessions-base machinery, which is wiring rather than build-server
/// behaviour.
pub fn build_bsp_service_entry(deps: bsp_service::DaemonBspDeps) -> tddy_rpc::ServiceEntry {
    let server =
        tddy_service_interface::BspServiceServer::new(bsp_service::DaemonBspService::new(deps));
    tddy_rpc::ServiceEntry {
        name: "bsp.BspService",
        service: std::sync::Arc::new(server) as std::sync::Arc<dyn tddy_rpc::RpcService>,
    }
}

#[cfg(test)]
mod unbundle_service_entry_tests {
    use std::path::Path;
    use std::sync::Arc;

    /// A resolver no test here calls: the entry's name is decided at construction, not per request.
    fn an_unused_session_path_resolver() -> super::bsp_service::SessionPathsResolver {
        Arc::new(|_token: &str, _session_id: &str| {
            Err(tddy_rpc::Status::unauthenticated(
                "invalid or expired session",
            ))
        })
    }

    #[test]
    fn names_the_service_the_wiring_layer_registers() {
        // Given — the entry the daemon's wiring layer builds, over an engine the entry's
        // construction never calls (the name is decided at construction, not per request).
        struct AnUnusedEngine;

        impl tddy_build_api::api::BuildTargetLister for AnUnusedEngine {
            fn list(
                &self,
                _repo_root: &Path,
                _query: &tddy_build_api::api::BuildListQuery,
            ) -> Result<serde_json::Value, tddy_build_api::api::BuildError> {
                unreachable!("the entry's name is decided at construction")
            }
        }

        #[async_trait::async_trait]
        impl tddy_build_api::api::BuildEngine for AnUnusedEngine {
            fn discover(
                &self,
                _repo_root: &Path,
            ) -> Result<
                Vec<(std::path::PathBuf, tddy_build_api::api::BuildManifest)>,
                tddy_build_api::api::BuildError,
            > {
                unreachable!("the entry's name is decided at construction")
            }

            fn lower(
                &self,
                _target: &tddy_build_api::api::BuildTarget,
                _mode: tddy_build_api::api::BuildMode,
                _registry: &tddy_build_api::api::PluginRegistry,
            ) -> Result<Vec<tddy_build_api::api::BuildAction>, tddy_build_api::api::BuildError>
            {
                unreachable!("the entry's name is decided at construction")
            }

            async fn build(
                &self,
                _request: tddy_build_api::api::BuildRequest,
            ) -> Result<serde_json::Value, tddy_build_api::api::BuildError> {
                unreachable!("the entry's name is decided at construction")
            }
        }

        struct UnusedCatalogs;

        #[async_trait::async_trait]
        impl tddy_session_catalog_api::api::SessionCatalogs for UnusedCatalogs {
            async fn open_and_populate(
                &self,
                _session_dir: &Path,
                _sources: tddy_session_catalog_api::api::SessionCatalogSources<'_>,
            ) -> Result<Arc<dyn tddy_session_catalog_api::api::BuildTargetListing>, String>
            {
                unreachable!("the entry's name is decided at construction")
            }

            async fn populate(
                &self,
                _session_dir: &Path,
                _sources: tddy_session_catalog_api::api::SessionCatalogSources<'_>,
            ) -> Result<(), String> {
                unreachable!("the entry's name is decided at construction")
            }
        }

        struct UnusedActions;

        impl tddy_session_store_api::api::session_actions::ActionSummaryLister for UnusedActions {
            fn list_action_summaries(
                &self,
                _session_dir: Option<&Path>,
                _repo_root: Option<&Path>,
                _tddy_data_dir: &Path,
                _query: &tddy_session_store_api::api::session_actions::DiscoveryQuery,
            ) -> Result<
                tddy_session_store_api::api::session_actions::ActionListResult,
                tddy_session_store_api::api::session_actions::SessionActionsError,
            > {
                unreachable!("the entry's name is decided at construction")
            }
        }

        let entry = super::build_bsp_service_entry(super::bsp_service::DaemonBspDeps {
            fs: tddy_fs_testing::disk_fs(),
            engine: Arc::new(AnUnusedEngine),
            registry: Arc::new(tddy_build_api::api::PluginRegistry::new()),
            resolver: an_unused_session_path_resolver(),
            tddy_data_dir: std::path::PathBuf::from("/unused"),
            tasks: std::sync::Arc::new(tddy_task_contract::MemTasks::new()),
            catalogs: Arc::new(UnusedCatalogs),
            actions: Arc::new(UnusedActions),
        });

        // Then
        assert_eq!(entry.name, "bsp.BspService");
    }
}
