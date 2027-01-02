//! `code_navigation.CodeNavigationService` — definition, references and hover for the web's code
//! pane, answered by the warm code-intelligence index.
//!
//! The service owns no index. Each request is authorised exactly as `worktree.WorktreeService`
//! authorises a file read ([`ListedWorktrees::resolve_listed_worktree`]: token → OS user →
//! project main repo on this host → `git worktree list` membership), then forwarded to
//! `code_index.CodeIndexService` with the listed worktree as its workspace root, over the channel
//! [`IndexChannelSource::connect`] dials — which, for the daemon's registry, starts the index daemon
//! on the first request. The port keeps this crate from naming the registry, which stays with the
//! daemon's wiring.
//!
//! Without an `index_daemon:` configuration section there is no source, and every method answers
//! `FAILED_PRECONDITION` naming that section. There is deliberately no fallback to the agent-tool
//! language server: two indexes answering the same pane would disagree.
//!
//! `CodeSession` — the code pane's bidirectional stream — lives in [`crate::code_session`];
//! `WatchCodeIndex` follows `code_index.WatchRoot` for the session's worktree and never warms it —
//! it dials only an index daemon that is already running ([`IndexChannelSource::connect_if_running`]).
//!
//! Whether a worktree has an index at all is [`has_an_index`]: a Rust workspace, or a tree holding a
//! file one of the host's language supports claims and serves — an extension-only worktree whose
//! language has a configured server (`#reshape` extension-language-server, R7). The host says which
//! worktrees those are, as the [`IndexedWorkspaces`] it hands [`CodeNavigationServiceImpl::new`].

use std::path::Path;
use std::sync::Arc;

use tddy_code_restructuring_api::api::plan_listing::PlanListing;
use tddy_index_daemon_interface::proto::code_index as index;
use tddy_index_daemon_interface::proto::tonic_code_index::code_index_service_client::CodeIndexServiceClient;
use tddy_index_daemon_interface::IndexedWorkspaces;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::code_navigation::{
    CodeIndexProgress, CodeNavigationService, CodeNavigationServiceServer, CodeSessionEvent,
    CodeSessionRequest, DefinitionRequest, DefinitionResponse, HoverRequest, HoverResponse,
    OpenPlanRequest, PlanRunEvent, PlanSnapshot, ReferencesRequest, ReferencesResponse,
    RunPlanRequest, SourcePosition, WatchCodeIndexRequest, WatchPlanRequest,
};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_api::api::worktree_inspection::ListedWorktrees;
use tddy_worktree_service_rules::files::validate_rel_path_shape;
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::Channel;

/// How many progress messages `WatchCodeIndex` buffers for a reader that has not drained them yet.
const WATCH_BUFFER: usize = 8;

pub(crate) mod convert;
mod index_channel;
mod plan;
pub(crate) mod position_query;

use convert::{index_position, web_definition, web_hover, web_progress, web_references};
use index_channel::index_daemon_unavailable;
pub(crate) use index_channel::{connect_index, has_an_index, index_source};
use position_query::PositionQuery;

pub use crate::api::{IndexChannelError, IndexChannelSource, CODE_NAVIGATION_SERVICE};

/// `code_navigation.CodeNavigationService`, over this daemon's worktree authorisation and its
/// managed index daemon.
pub struct CodeNavigationServiceImpl {
    /// The filesystem port the session worktrees and index supports are resolved through,
    /// shared with the daemon that serves this entry.
    fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The git a plan's rows are read with, resolved at each read.
    git: tddy_git_exec_contract::GitResolver,
    /// Whose `resolve_listed_worktree` gates every request, so this service can never reach a path
    /// the worktree service would refuse to read.
    worktrees: Arc<dyn ListedWorktrees>,
    /// The git-gated read a plan file is opened through, the worktree service's own gate.
    files: Arc<dyn WorktreeFiles>,
    /// The index daemon this runtime manages; `None` when no `index_daemon:` section asked for one.
    index_daemon: Option<Arc<dyn IndexChannelSource>>,
    /// Which worktrees the index daemon serves, as the host that built its languages answers.
    workspaces: Arc<dyn IndexedWorkspaces>,
    /// Lists the operations of a plan file, for the plan dialog's rows.
    plans: Arc<dyn PlanListing>,
}

/// An authorised request, ready to be asked of the index: a client on the index daemon's channel
/// and the question in the index's own terms.
struct Forward {
    client: CodeIndexServiceClient<Channel>,
    workspace_root: String,
    file: String,
    position: Option<index::SourcePosition>,
}

impl CodeNavigationServiceImpl {
    /// A service authorising through `worktrees` and forwarding to `index_daemon`, when there is one.
    /// `workspaces` says which worktrees have an index ([`has_an_index`]), and `plans` lists a plan
    /// file's operations.
    #[must_use]
    pub fn new(
        fs: Arc<dyn tddy_fs_contract::Fs>,
        git: tddy_git_exec_contract::GitResolver,
        worktrees: Arc<dyn ListedWorktrees>,
        files: Arc<dyn WorktreeFiles>,
        index_daemon: Option<Arc<dyn IndexChannelSource>>,
        workspaces: Arc<dyn IndexedWorkspaces>,
        plans: Arc<dyn PlanListing>,
    ) -> Self {
        Self {
            fs,
            git,
            worktrees,
            files,
            index_daemon,
            workspaces,
            plans,
        }
    }

    /// The one path every method takes: authorise the worktree as `WorktreeService` does, refuse a
    /// `rel_path` that leaves it, require the index daemon, and dial it — which starts it on the
    /// first request. Nothing is started for a request that fails an earlier step.
    async fn authorise_and_connect(
        &self,
        session_token: &str,
        project_id: &str,
        worktree_path: &str,
        rel_path: &str,
        position: Option<SourcePosition>,
    ) -> Result<Forward, Status> {
        let root =
            self.worktrees
                .resolve_listed_worktree(session_token, project_id, worktree_path)?;
        let file = validate_rel_path_shape(rel_path)?;
        Ok(Forward {
            client: connect_index(self.index_daemon.as_ref()).await?,
            workspace_root: root.display().to_string(),
            file,
            position: position.map(index_position),
        })
    }
}

impl Forward {
    /// The client, and the position question this request asks of it.
    fn into_position_query(self) -> (CodeIndexServiceClient<Channel>, PositionQuery) {
        let query = PositionQuery {
            workspace_root: self.workspace_root,
            file: self.file,
            position: self.position,
        };
        (self.client, query)
    }
}

#[async_trait::async_trait]
impl CodeNavigationService for CodeNavigationServiceImpl {
    type WatchCodeIndexStream = ReceiverStream<Result<CodeIndexProgress, Status>>;
    type WatchPlanStream = ReceiverStream<Result<PlanSnapshot, Status>>;
    type RunPlanStream = ReceiverStream<Result<PlanRunEvent, Status>>;
    type CodeSessionStream = ReceiverStream<Result<CodeSessionEvent, Status>>;

    /// Where the symbol at a position is defined.
    async fn definition(
        &self,
        request: Request<DefinitionRequest>,
    ) -> Result<Response<DefinitionResponse>, Status> {
        let r = request.into_inner();
        let (mut client, query) = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                r.position,
            )
            .await?
            .into_position_query();
        let answer = query
            .definition(&mut client)
            .await
            .map_err(tddy_service_interface::to_rpc_status)?;
        Ok(Response::new(web_definition(answer)))
    }

    /// Every reference to the symbol at a position.
    async fn references(
        &self,
        request: Request<ReferencesRequest>,
    ) -> Result<Response<ReferencesResponse>, Status> {
        let r = request.into_inner();
        let (mut client, query) = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                r.position,
            )
            .await?
            .into_position_query();
        let answer = query
            .references(&mut client)
            .await
            .map_err(tddy_service_interface::to_rpc_status)?;
        Ok(Response::new(web_references(answer)))
    }

    /// The hover text of the symbol at a position.
    async fn hover(
        &self,
        request: Request<HoverRequest>,
    ) -> Result<Response<HoverResponse>, Status> {
        let r = request.into_inner();
        let (mut client, query) = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                r.position,
            )
            .await?
            .into_position_query();
        let answer = query
            .hover(&mut client)
            .await
            .map_err(tddy_service_interface::to_rpc_status)?;
        Ok(Response::new(web_hover(answer)))
    }

    /// The session's worktree's code index: its current state, then every change, whoever started
    /// the load — until the client leaves. Never starts a load, nor the index daemon: a session
    /// whose record names no Rust worktree yet, a daemon without an `index_daemon:` section, or an
    /// index daemon nothing has started yet ends the stream at once with no message.
    async fn watch_code_index(
        &self,
        request: Request<WatchCodeIndexRequest>,
    ) -> Result<Response<Self::WatchCodeIndexStream>, Status> {
        let r = request.into_inner();
        // The session must be the caller's, as the worktree service decides it, before its record
        // is read or its worktree's progress — an `error` can carry paths — is followed.
        let session_dir = self
            .worktrees
            .resolve_owned_session_dir(&r.session_token, &r.session_id)?;
        let worktree = session_worktree(&self.fs, &session_dir)?;
        let (tx, rx) = tokio::sync::mpsc::channel(WATCH_BUFFER);
        let (Some(worktree), Some(source)) = (
            worktree.filter(|root| has_an_index(self.workspaces.as_ref(), root)),
            self.index_daemon.as_ref(),
        ) else {
            // Nothing to follow: an empty stream, so no indicator shows.
            return Ok(Response::new(ReceiverStream::new(rx)));
        };
        let Some(channel) = source
            .connect_if_running()
            .await
            .map_err(|err| index_daemon_unavailable(&err))?
        else {
            // No index daemon running, so no index is loaded or loading: nothing to follow.
            return Ok(Response::new(ReceiverStream::new(rx)));
        };
        let progress = CodeIndexServiceClient::new(channel)
            .watch_root(index::WatchRootRequest {
                workspace_root: worktree.display().to_string(),
            })
            .await
            .map_err(tddy_service_interface::to_rpc_status)?
            .into_inner();
        tokio::spawn(forward_progress(progress, tx));
        Ok(Response::new(ReceiverStream::new(rx)))
    }

    /// The code pane's conversation with its worktree's index: warms it, streams its progress, and
    /// answers queries — holding those asked while the index loads. See [`crate::code_session`].
    async fn code_session(
        &self,
        request: Request<tddy_rpc::Streaming<CodeSessionRequest>>,
    ) -> Result<Response<Self::CodeSessionStream>, Status> {
        Ok(Response::new(crate::code_session::start(
            Arc::clone(&self.worktrees),
            self.index_daemon.clone(),
            Arc::clone(&self.workspaces),
            request.into_inner(),
        )))
    }

    /// Open a plan file of the session's worktree: load it into the index's plan store and answer
    /// its operations with their status and staleness.
    async fn open_plan(
        &self,
        request: Request<OpenPlanRequest>,
    ) -> Result<Response<PlanSnapshot>, Status> {
        let r = request.into_inner();
        let mut forward = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                None,
            )
            .await?;
        let rows = plan::read_plan_rows(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &self.files,
            self.plans.as_ref(),
            Path::new(&forward.workspace_root),
            &forward.file,
        )
        .await?;
        let snapshot = plan::open_snapshot(
            &mut forward.client,
            &forward.workspace_root,
            &forward.file,
            &rows,
        )
        .await?;
        Ok(Response::new(snapshot))
    }

    /// A plan's operations as their status and staleness change: the current snapshot, then a new
    /// one whenever the store reports something different, until the client goes away.
    async fn watch_plan(
        &self,
        request: Request<WatchPlanRequest>,
    ) -> Result<Response<Self::WatchPlanStream>, Status> {
        let r = request.into_inner();
        let mut forward = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                None,
            )
            .await?;
        let rows = plan::read_plan_rows(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &self.files,
            self.plans.as_ref(),
            Path::new(&forward.workspace_root),
            &forward.file,
        )
        .await?;
        let last = plan::open_snapshot(
            &mut forward.client,
            &forward.workspace_root,
            &forward.file,
            &rows,
        )
        .await?;
        let (tx, rx) = tokio::sync::mpsc::channel(WATCH_BUFFER);
        tokio::spawn(plan::follow(
            forward.client,
            forward.workspace_root,
            forward.file,
            rows,
            last,
            tx,
        ));
        Ok(Response::new(ReceiverStream::new(rx)))
    }

    /// Apply a plan through the warm index, streaming each operation's outcome. A run the index
    /// stops on an error ends with a `failure` event.
    async fn run_plan(
        &self,
        request: Request<RunPlanRequest>,
    ) -> Result<Response<Self::RunPlanStream>, Status> {
        let r = request.into_inner();
        let mut forward = self
            .authorise_and_connect(
                &r.session_token,
                &r.project_id,
                &r.worktree_path,
                &r.rel_path,
                None,
            )
            .await?;
        let rows = plan::read_plan_rows(
            &crate::resolved_git(&self.git)?,
            &self.fs,
            &self.files,
            self.plans.as_ref(),
            Path::new(&forward.workspace_root),
            &forward.file,
        )
        .await?;
        let events = forward
            .client
            .apply(index::ApplyRequest {
                workspace_root: forward.workspace_root,
                plan: forward.file,
                dry_run: false,
                resume: false,
                from: None,
                stop_after: None,
            })
            .await
            .map_err(tddy_service_interface::to_rpc_status)?
            .into_inner();
        let (tx, rx) = tokio::sync::mpsc::channel(WATCH_BUFFER);
        tokio::spawn(plan::relay_run(events, rows, tx));
        Ok(Response::new(ReceiverStream::new(rx)))
    }
}

/// The worktree `session_dir`'s `.session.yaml` records, or `None` while it records none — a session
/// whose worktree does not exist yet has no index to follow.
fn session_worktree(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
) -> Result<Option<std::path::PathBuf>, Status> {
    let metadata =
        tddy_changeset_api::api::session_metadata::read_session_metadata_on(&**fs, session_dir)
            .map_err(|err| {
                Status::failed_precondition(format!(
                    "the session's .session.yaml cannot be read: {err}"
                ))
            })?;
    Ok(metadata.repo_path.map(std::path::PathBuf::from))
}

/// Relays a root's `WatchRoot` progress to `tx`, in the web's vocabulary, until the index ends the
/// stream or the client leaves. A broken stream ends the client's with the index's status.
async fn forward_progress(
    mut progress: tonic::Streaming<index::IndexProgress>,
    tx: tokio::sync::mpsc::Sender<Result<CodeIndexProgress, Status>>,
) {
    loop {
        let next = tokio::select! {
            next = progress.message() => next,
            () = tx.closed() => return,
        };
        let item = match next {
            Ok(Some(update)) => Ok(web_progress(update)),
            Ok(None) => return,
            Err(status) => Err(tddy_service_interface::to_rpc_status(status)),
        };
        let broken = item.is_err();
        if tx.send(item).await.is_err() || broken {
            return;
        }
    }
}

/// The `code_navigation.CodeNavigationService` entry the runtime registers.
#[must_use]
pub fn build_code_navigation_entry(service: CodeNavigationServiceImpl) -> tddy_rpc::ServiceEntry {
    let server = CodeNavigationServiceServer::from_arc(Arc::new(service));
    tddy_rpc::ServiceEntry {
        name: CODE_NAVIGATION_SERVICE,
        service: Arc::new(server) as Arc<dyn tddy_rpc::RpcService>,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn a_rel_path_that_leaves_the_worktree_is_refused_before_anything_is_forwarded() {
        for escaping in ["../secret.rs", "src/../../secret.rs", "/etc/passwd"] {
            // Given a rel_path that is traversal or absolute
            // When its shape is checked, as every method does before dialling the index
            let refusal = validate_rel_path_shape(escaping)
                .expect_err("a path that leaves the worktree is refused");

            // Then it is an invalid argument
            assert_eq!(
                refusal.code(),
                tddy_rpc::Code::InvalidArgument,
                "{escaping}"
            );
        }
    }

    #[test]
    fn a_plain_relative_path_is_accepted_as_it_is() {
        let accepted = validate_rel_path_shape("src/main.rs").expect("a relative path");
        assert_eq!(Path::new(&accepted), Path::new("src/main.rs"));
    }
}
