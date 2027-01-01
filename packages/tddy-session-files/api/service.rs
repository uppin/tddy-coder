//! What a host hands the session-files service, and the service as a caller names it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_git_exec_contract::GitResolver;
use tddy_rpc::Status;
use tddy_service_interface::proto::session_files::{
    ContextFileBatchChunk, ContextFileChunk, ContextManifestEntry, HostDocumentChunk,
    SessionFilesService,
};
use tddy_worktree_service_api::api::stream::MpscResultStream;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

/// A host's `session_files.SessionFilesService` surface.
pub type LocalSessionFiles = dyn SessionFilesService<
    StreamContextManifestStream = MpscResultStream<ContextManifestEntry>,
    StreamReadContextFileStream = MpscResultStream<ContextFileChunk>,
    StreamReadContextFileBatchStream = MpscResultStream<ContextFileBatchChunk>,
    StreamReadHostDocumentStream = MpscResultStream<HostDocumentChunk>,
>;

/// Resolves a session token to the OS user that owns it, or to the refusal.
///
/// A `Result` rather than the kernel's `Option`-returning `SessionUserResolver`
/// because the two refusals here send a caller to different remedies and must not collapse into
/// one: an unknown or expired token is `UNAUTHENTICATED` and the caller re-authenticates, while a
/// known GitHub user with no OS-user mapping is `PERMISSION_DENIED` and only an operator can fix
/// it. The mapping table is the daemon's config, so the distinction can only be drawn where the
/// closure is built.
pub type OsUserResolver = Arc<dyn Fn(&str) -> Result<String, Status> + Send + Sync>;

/// The checkout a session's agent guidance is read from, and the allow-list row it is served under.
///
/// Both come from what the serving daemon *persisted* about the session rather than from the
/// request: authorization on this path is per OS user, so a caller holding a valid token for one of
/// its sessions can name any other session of the same user — and if the request's `agent` field
/// decided the row, it could also name any row, and be served that checkout's `.claude/**`,
/// `.cursor/**` and `.mcp.json`. Those are the files that routinely carry API tokens in MCP `env`
/// blocks.
pub struct SessionContextScope {
    pub worktree_root: PathBuf,
    pub globs: Vec<String>,
    /// The session agent's guidance files (its spec's `instructions.files`).
    pub guidance_files: Vec<PathBuf>,
}

/// Resolves one request to the checkout and allow-list row it may read.
///
/// A port rather than a lookup the service performs, because resolving a session to its checkout
/// reads the sandbox registry as well as the session metadata, and both stay in the host. What the
/// service owns is the reading and the refusals, and those need only the root and the row.
pub trait SessionContextScopes: Send + Sync {
    fn scope_for(
        &self,
        session_token: &str,
        session_id: &str,
        requested_agent: &str,
    ) -> Result<SessionContextScope, Status>;
}

/// Everything the thirteen handlers need from the host they run on.
///
/// A struct rather than seven positional parameters: they are all wiring, and two of them are
/// `PathBuf`s that a call site could silently swap for each other — a data dir passed as a staging
/// base would resolve every scope root one directory off and refuse everything as absent.
pub struct SessionFilesPorts {
    /// Session token to the OS user that owns it. The staging root and every host-document scope
    /// root is resolved under this user, never under the referencing client's.
    pub os_users: OsUserResolver,
    /// The daemon's data dir. `projects/` under it answers the `PROJECT_REPO` scope, and the
    /// sessions base a token's owner reads under is the root itself (`<data root>/sessions`).
    pub tddy_data_dir: PathBuf,
    /// The restart-cleared pre-session staging base.
    pub staging_base_dir: PathBuf,
    /// This host's configured `max_attachment_bytes` — the cap a context read and a streamed host
    /// document are refused by *before* their first frame, rather than truncated at.
    pub max_attachment_bytes: u64,
    /// This daemon's instance id, stamped on every staged-attachment entry it answers with so a
    /// `StagedAttachmentRef` names the host holding the bytes.
    pub daemon_instance_id: String,
    /// Where a context read is served from.
    pub context_scopes: Arc<dyn SessionContextScopes>,
    /// How long one blocking context read may take before the call is refused — this host's
    /// `spawn_worker_request_timeout` (`spawn_worker_request_timeout_secs`), which is the key the
    /// refusal names so an operator who hits it knows what to raise.
    ///
    /// Supplied by the daemon rather than chosen by the service, like every other field above: the
    /// budget is an operator's tuning of the host doing the reading, not a property of this
    /// subsystem. It is the same budget the daemon gives its other filesystem work, so a context
    /// read and a worktree build on one host cannot disagree about how long that host is allowed
    /// to take.
    pub context_read_deadline: Duration,
    /// The filesystem this host reads and writes through — `DiskFs` in production, `MemFs` in a
    /// test that drives the service without touching disk.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The git that lists the files of a session's worktree.
    pub git: GitResolver,
    /// The git-gated reads of a session's worktree, injected by the wiring. `None` refuses, by name,
    /// a document read out of a worktree.
    pub worktree_files: Option<Arc<dyn WorktreeFiles>>,
    /// The context tree a context read and its manifest are walked with, injected by the wiring.
    pub context_tree: Arc<dyn tddy_sandbox_api::api::ContextTree>,
    /// This host's project registry.
    pub projects: Arc<dyn tddy_projects_api::api::ProjectStore>,
}
