//! The service implementation, and the entry a host registers it as.
//!
//! Every method is a routing table entry: it hands the decoded request to [`crate::operations`]
//! (the streaming restructure half), [`crate::queries`] (the unary restructure half),
//! [`crate::analyze`] (everything about coverage and complexity), `crate::navigation`
//! (definition, references and hover), `crate::symbols` (symbols and diagnostics), `crate::warm` or
//! `crate::watch_root` (a root's index progress) and does nothing else, so this file stays readable
//! as the list of what the coordinate answers to.

use std::sync::Arc;

use tddy_lsp::LspRegistry;
use tokio_stream::wrappers::ReceiverStream;

use crate::analyze;
use crate::index::WorkspaceIndex;
use crate::navigation;
use crate::operations;
use crate::proto::code_index::{
    AnalyzeEvent, AnchorsRequest, AnchorsResponse, ApplyRequest, CheckRequest, CodeIndexService,
    CodeIndexServiceServer, ComplexityRequest, ComplexityResponse, CoverageRequest,
    DefinitionRequest, DefinitionResponse, DiagnosticsRequest, DiagnosticsResponse,
    DuplicateTestsRequest, HoverRequest, HoverResponse, IndexProgress, ListPlansRequest,
    LoadPlansRequest, PlanStatusRequest, PlanStatusResponse, PlansResponse, ReferencesRequest,
    ReferencesResponse, ReportRequest, ReportResponse, RestructureEvent, SnapshotRequest,
    SnapshotResponse, SymbolsRequest, SymbolsResponse, UnloadPlansRequest, VerifyRequest,
    VerifyResponse, WarmRequest, WatchRootRequest, WorkspacesRequest, WorkspacesResponse,
};
use crate::queries;
use crate::queries::verify;
use crate::symbols;
use crate::CODE_INDEX_SERVICE;

/// A stream of events a running operation reports as it goes.
///
/// A channel rather than a materialised list, because the point of streaming these operations is
/// that the caller hears about a seven-minute index while it is happening. It is also the
/// back-channel that tells the service its caller has gone: a send into a dropped receiver fails,
/// and that failure is the only disconnect signal a handler gets.
pub type EventStream<T> = ReceiverStream<Result<T, tddy_rpc::Status>>;

/// What the service needs from its host, as one struct because every field is wiring rather than
/// behaviour — the shape `tddy_terminal_rpc::TerminalSessionPorts` established.
pub struct CodeIndexPorts {
    /// Where the warm language servers live, keyed by `(workspace root, language)`. The host owns
    /// it so the same registry can be reaped on the host's own schedule and shared with anything
    /// else the process serves.
    pub servers: LspRegistry,
    /// How often a run that is waiting — for an index, or its turn on a root — says what it is
    /// waiting for. Not a budget: nothing a run waits on ends at it. Production passes
    /// [`tddy_code_restructuring::backends::rust::WAIT_HEARTBEAT`]; a test passes a short one so it
    /// need not wait to hear a beat.
    pub wait_heartbeat: std::time::Duration,
    /// The filesystem port tree snapshots, plans and analyses run through.
    pub fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The git every restructure this daemon applies runs: resolved once by the wiring that
    /// started the daemon.
    pub git: tddy_git_exec_contract::GitProgram,
    /// What coverage, reports, duplicate detection and complexity are run through.
    pub analysis: std::sync::Arc<dyn tddy_code_analysis_api::api::CodeAnalysis>,
}

/// `code_index.CodeIndexService`, over a registry of warm language servers.
///
/// Lets go of a server unused for the registry's idle limit, checking every
/// `min(60 s, idle limit)` for as long as the service lives.
///
/// # Panics
///
/// Built outside a Tokio runtime: the reaper is spawned on the runtime that builds the service,
/// which is the one every host already serves it on.
pub struct CodeIndexServiceImpl {
    index: WorkspaceIndex,
    /// Stops the reaper when this service is dropped.
    _reaper: tokio_util::sync::DropGuard,
}

impl CodeIndexServiceImpl {
    #[must_use]
    pub fn new(ports: CodeIndexPorts) -> Self {
        Self::reaping(
            WorkspaceIndex::new(ports.servers, ports.fs, ports.git, ports.analysis)
                .with_wait_heartbeat(ports.wait_heartbeat),
        )
    }

    /// [`CodeIndexServiceImpl::new`] for a host that registered languages beyond Rust: the files
    /// `supports` claim are answered by the support that claims them (`#reshape`
    /// extension-outline, R8). `ports.servers` must allow each support's launch.
    #[must_use]
    pub fn with_supports(
        ports: CodeIndexPorts,
        supports: Arc<tddy_code_restructuring::SupportRegistry>,
    ) -> Self {
        Self::reaping(
            WorkspaceIndex::new(ports.servers, ports.fs, ports.git, ports.analysis)
                .with_wait_heartbeat(ports.wait_heartbeat)
                .with_supports(supports),
        )
    }

    /// A service over `index`, its idle servers reaped until it is dropped.
    fn reaping(index: WorkspaceIndex) -> Self {
        let stop = tokio_util::sync::CancellationToken::new();
        index.spawn_reaper(stop.clone());
        Self {
            index,
            _reaper: stop.drop_guard(),
        }
    }

    /// This service, also verifying the changed files of `languages` — the installed extension
    /// languages a host registered with [`CodeIndexServiceImpl::with_supports`] — by their servers'
    /// new error diagnostics and their grammars' parse (`#reshape` extension-code-actions, R5).
    #[must_use]
    pub fn with_verified_languages(
        self,
        languages: Vec<tddy_zed_extensions::ExtensionSupport>,
    ) -> Self {
        Self {
            index: self.index.with_verified_languages(languages),
            _reaper: self._reaper,
        }
    }

    /// Write every plan any root holds back to disk now, for a process about to stop.
    ///
    /// Plans are written back shortly after they change, but "shortly" is a delay, and a process
    /// that exits inside it takes the change with it. Every plan is tried even when one cannot be
    /// written; the first refusal is returned.
    pub async fn flush_plans(&self) -> tddy_code_restructuring::Result<()> {
        self.index.flush_plans().await
    }
}

#[async_trait::async_trait]
impl CodeIndexService for CodeIndexServiceImpl {
    type WarmStream = EventStream<IndexProgress>;
    type WatchRootStream = EventStream<IndexProgress>;
    type CheckStream = EventStream<RestructureEvent>;
    type ApplyStream = EventStream<RestructureEvent>;
    type CoverageStream = EventStream<AnalyzeEvent>;
    type DuplicateTestsStream = EventStream<AnalyzeEvent>;

    /// Load a workspace root's crate graph and report progress until it is ready.
    async fn warm(
        &self,
        request: tddy_rpc::Request<WarmRequest>,
    ) -> Result<tddy_rpc::Response<Self::WarmStream>, tddy_rpc::Status> {
        let request = request.into_inner();
        crate::warm::serve_warm(&self.index, &request.workspace_root)
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Follow a workspace root's index without starting one.
    async fn watch_root(
        &self,
        request: tddy_rpc::Request<WatchRootRequest>,
    ) -> Result<tddy_rpc::Response<Self::WatchRootStream>, tddy_rpc::Status> {
        let request = request.into_inner();
        crate::watch_root::serve_watch_root(&self.index, &request.workspace_root)
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Report every finding in a plan without writing anything.
    async fn check(
        &self,
        request: tddy_rpc::Request<CheckRequest>,
    ) -> Result<tddy_rpc::Response<Self::CheckStream>, tddy_rpc::Status> {
        operations::serve_check(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Execute a plan against the working tree.
    async fn apply(
        &self,
        request: tddy_rpc::Request<ApplyRequest>,
    ) -> Result<tddy_rpc::Response<Self::ApplyStream>, tddy_rpc::Status> {
        operations::serve_apply(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Rewrite a plan's snapshot header, re-resolving its item anchors on the warm index.
    async fn snapshot(
        &self,
        request: tddy_rpc::Request<SnapshotRequest>,
    ) -> Result<tddy_rpc::Response<SnapshotResponse>, tddy_rpc::Status> {
        queries::serve_snapshot(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Emit the range anchor covering a named run of items.
    async fn anchors(
        &self,
        request: tddy_rpc::Request<AnchorsRequest>,
    ) -> Result<tddy_rpc::Response<AnchorsResponse>, tddy_rpc::Status> {
        queries::serve_anchors(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Report how far a plan's journal got.
    async fn plan_status(
        &self,
        request: tddy_rpc::Request<PlanStatusRequest>,
    ) -> Result<tddy_rpc::Response<PlanStatusResponse>, tddy_rpc::Status> {
        queries::serve_plan_status(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Load plans into the root's store.
    async fn load_plans(
        &self,
        request: tddy_rpc::Request<LoadPlansRequest>,
    ) -> Result<tddy_rpc::Response<PlansResponse>, tddy_rpc::Status> {
        queries::serve_load_plans(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Flush and drop plans from the root's store.
    async fn unload_plans(
        &self,
        request: tddy_rpc::Request<UnloadPlansRequest>,
    ) -> Result<tddy_rpc::Response<PlansResponse>, tddy_rpc::Status> {
        queries::serve_unload_plans(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// The plans the root's store holds.
    async fn list_plans(
        &self,
        request: tddy_rpc::Request<ListPlansRequest>,
    ) -> Result<tddy_rpc::Response<PlansResponse>, tddy_rpc::Status> {
        queries::serve_list_plans(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Compare the tree's statement multiset against a git ref.
    async fn verify(
        &self,
        request: tddy_rpc::Request<VerifyRequest>,
    ) -> Result<tddy_rpc::Response<VerifyResponse>, tddy_rpc::Status> {
        verify::serve_verify(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Build the instrumented tests and capture a coverage profile per test.
    async fn coverage(
        &self,
        request: tddy_rpc::Request<CoverageRequest>,
    ) -> Result<tddy_rpc::Response<Self::CoverageStream>, tddy_rpc::Status> {
        analyze::serve_coverage(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Join a capture against the complexity of the tree it measured.
    async fn report(
        &self,
        request: tddy_rpc::Request<ReportRequest>,
    ) -> Result<tddy_rpc::Response<ReportResponse>, tddy_rpc::Status> {
        analyze::serve_report(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Report tests whose coverage signatures are identical or contained in another's.
    async fn duplicate_tests(
        &self,
        request: tddy_rpc::Request<DuplicateTestsRequest>,
    ) -> Result<tddy_rpc::Response<Self::DuplicateTestsStream>, tddy_rpc::Status> {
        analyze::serve_duplicate_tests(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Score every function in one source file for cyclomatic complexity.
    async fn complexity(
        &self,
        request: tddy_rpc::Request<ComplexityRequest>,
    ) -> Result<tddy_rpc::Response<ComplexityResponse>, tddy_rpc::Status> {
        analyze::serve_complexity(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Report which workspace roots this process holds an index for.
    async fn workspaces(
        &self,
        _request: tddy_rpc::Request<WorkspacesRequest>,
    ) -> Result<tddy_rpc::Response<WorkspacesResponse>, tddy_rpc::Status> {
        Ok(tddy_rpc::Response::new(
            operations::serve_workspaces(&self.index).await,
        ))
    }

    /// Where the symbol at a position is defined.
    async fn definition(
        &self,
        request: tddy_rpc::Request<DefinitionRequest>,
    ) -> Result<tddy_rpc::Response<DefinitionResponse>, tddy_rpc::Status> {
        navigation::serve_definition(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// Every reference to the symbol at a position.
    async fn references(
        &self,
        request: tddy_rpc::Request<ReferencesRequest>,
    ) -> Result<tddy_rpc::Response<ReferencesResponse>, tddy_rpc::Status> {
        navigation::serve_references(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// The hover text of the symbol at a position.
    async fn hover(
        &self,
        request: tddy_rpc::Request<HoverRequest>,
    ) -> Result<tddy_rpc::Response<HoverResponse>, tddy_rpc::Status> {
        navigation::serve_hover(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// The symbols of a file, or the root's symbols matching a query.
    async fn symbols(
        &self,
        request: tddy_rpc::Request<SymbolsRequest>,
    ) -> Result<tddy_rpc::Response<SymbolsResponse>, tddy_rpc::Status> {
        symbols::serve_symbols(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }

    /// What the language server reports wrong with a file.
    async fn diagnostics(
        &self,
        request: tddy_rpc::Request<DiagnosticsRequest>,
    ) -> Result<tddy_rpc::Response<DiagnosticsResponse>, tddy_rpc::Status> {
        symbols::serve_diagnostics(&self.index, request.into_inner())
            .await
            .map(tddy_rpc::Response::new)
    }
}

/// The `code_index.CodeIndexService` entry a host's wiring layer registers.
///
/// Takes the whole [`CodeIndexPorts`] because every field is wiring. Built through `from_arc` so
/// the same implementation instance can be served over more than one transport at once — one warm
/// index behind both a gRPC listener and this process's stdio.
#[must_use]
pub fn build_code_index_entry(ports: CodeIndexPorts) -> tddy_rpc::ServiceEntry {
    let server = CodeIndexServiceServer::from_arc(Arc::new(CodeIndexServiceImpl::new(ports)));
    tddy_rpc::ServiceEntry {
        name: CODE_INDEX_SERVICE,
        service: Arc::new(server) as Arc<dyn tddy_rpc::RpcService>,
    }
}

/// [`build_code_index_entry`] for a host that registered languages beyond Rust — the built-ins,
/// then the installed extensions: anchors and a static check on a file one of `supports` claims
/// answer from that support's grammar (`#reshape` extension-outline, R8), and definition,
/// references and hover go to its server (extension-language-server, R7). `ports.servers` must
/// allow each support's launch.
#[must_use]
pub fn build_code_index_entry_with_supports(
    ports: CodeIndexPorts,
    supports: Arc<tddy_code_restructuring::SupportRegistry>,
) -> tddy_rpc::ServiceEntry {
    let service = CodeIndexServiceImpl::with_supports(ports, supports);
    let server = CodeIndexServiceServer::from_arc(Arc::new(service));
    tddy_rpc::ServiceEntry {
        name: CODE_INDEX_SERVICE,
        service: Arc::new(server) as Arc<dyn tddy_rpc::RpcService>,
    }
}
