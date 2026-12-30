//! Session-addressed BSP service for daemon-managed sessions.
//!
//! The per-session [`crate::BspServiceImpl`] is bound to one `(session_dir, repo_root)` at
//! construction — fine on the coder participant, which is single-session. Daemon-managed
//! claude-cli/cursor sessions instead share the daemon's one RPC surface, so every request must say
//! *which* session it targets. This service reads the `session_token`/`session_id` on each request,
//! resolves them to the session's worktree + catalog directory via the injected [`SessionPathsResolver`]
//! (built in `runtime.rs` from the daemon's token/user/sessions-base machinery), and delegates to a
//! `BspServiceImpl` scoped to that session.

use std::path::PathBuf;
use std::sync::Arc;

use crate::{BspServiceDeps, BspServiceImpl};
use async_trait::async_trait;
use tddy_build_api::api::{BuildEngine, PluginRegistry};
use tddy_fs_contract::Fs;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::bsp::{
    BspService, BuildTargetActionRequest, BuildTargetActionResponse, BuildTargetOutputPathsRequest,
    BuildTargetOutputPathsResponse, BuildTargetSourcesRequest, BuildTargetSourcesResponse,
    WorkspaceBuildTargetsRequest, WorkspaceBuildTargetsResponse, WorkspaceReloadRequest,
    WorkspaceReloadResponse,
};
use tddy_session_catalog_api::api::SessionCatalogs;
use tddy_session_store_api::api::session_actions::ActionSummaryLister;
use tddy_task_api::api::TasksFactory;

/// Resolves a `(session_token, session_id)` to that session's `(session_dir, repo_root)`, or a
/// `Status` error (unauthenticated / permission-denied / not-found). Injected so the resolution
/// policy (token verification, os-user mapping, sessions-base + `.session.yaml` lookup) lives in the
/// daemon wiring and this service stays testable with a fake.
pub type SessionPathsResolver =
    Arc<dyn Fn(&str, &str) -> Result<(PathBuf, PathBuf), Status> + Send + Sync>;

/// What [`DaemonBspService::new`] is built from: the ports the daemon's wiring chose.
pub struct DaemonBspDeps {
    pub fs: Arc<dyn Fs>,
    /// The build engine the daemon's wiring runs; each session's service executes through it.
    pub engine: Arc<dyn BuildEngine>,
    /// The build plugins the daemon's wiring chose.
    pub registry: Arc<PluginRegistry>,
    /// Resolves a request's session to its worktree and catalog directory.
    pub resolver: SessionPathsResolver,
    pub tddy_data_dir: PathBuf,
    /// The source of the task registry each session's populate scan runs on.
    pub tasks: Arc<dyn TasksFactory>,
    /// The session catalogs each session's service reads its build targets from.
    pub catalogs: Arc<dyn SessionCatalogs>,
    /// Discovers the action manifests each populate scan lists.
    pub actions: Arc<dyn ActionSummaryLister>,
}

/// A `bsp.BspService` that dispatches each request to the session it names.
pub struct DaemonBspService {
    deps: DaemonBspDeps,
}

impl DaemonBspService {
    pub fn new(deps: DaemonBspDeps) -> Self {
        Self { deps }
    }

    /// Resolve the request's session and build a `BspServiceImpl` scoped to it.
    fn session_impl(&self, token: &str, session_id: &str) -> Result<BspServiceImpl, Status> {
        let deps = &self.deps;
        let (session_dir, repo_root) = (deps.resolver)(token, session_id)?;
        Ok(BspServiceImpl::new(BspServiceDeps {
            fs: Arc::clone(&deps.fs),
            engine: Arc::clone(&deps.engine),
            registry: Arc::clone(&deps.registry),
            session_dir,
            repo_root,
            tddy_data_dir: deps.tddy_data_dir.clone(),
            tasks: Arc::clone(&deps.tasks),
            catalogs: Arc::clone(&deps.catalogs),
            actions: Arc::clone(&deps.actions),
        }))
    }
}

#[async_trait]
impl BspService for DaemonBspService {
    async fn workspace_build_targets(
        &self,
        request: Request<WorkspaceBuildTargetsRequest>,
    ) -> Result<Response<WorkspaceBuildTargetsResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.workspace_build_targets(Request::with_metadata(req, metadata))
            .await
    }

    async fn workspace_reload(
        &self,
        request: Request<WorkspaceReloadRequest>,
    ) -> Result<Response<WorkspaceReloadResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.workspace_reload(Request::with_metadata(req, metadata))
            .await
    }

    async fn build_target_sources(
        &self,
        request: Request<BuildTargetSourcesRequest>,
    ) -> Result<Response<BuildTargetSourcesResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.build_target_sources(Request::with_metadata(req, metadata))
            .await
    }

    async fn build_target_output_paths(
        &self,
        request: Request<BuildTargetOutputPathsRequest>,
    ) -> Result<Response<BuildTargetOutputPathsResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.build_target_output_paths(Request::with_metadata(req, metadata))
            .await
    }

    async fn build_target_compile(
        &self,
        request: Request<BuildTargetActionRequest>,
    ) -> Result<Response<BuildTargetActionResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.build_target_compile(Request::with_metadata(req, metadata))
            .await
    }

    async fn build_target_test(
        &self,
        request: Request<BuildTargetActionRequest>,
    ) -> Result<Response<BuildTargetActionResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.build_target_test(Request::with_metadata(req, metadata))
            .await
    }

    async fn build_target_run(
        &self,
        request: Request<BuildTargetActionRequest>,
    ) -> Result<Response<BuildTargetActionResponse>, Status> {
        let metadata = request.metadata().clone();
        let req = request.into_inner();
        let svc = self.session_impl(&req.session_token, &req.session_id)?;
        svc.build_target_run(Request::with_metadata(req, metadata))
            .await
    }
}
