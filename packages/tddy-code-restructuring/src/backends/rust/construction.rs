//! The two ways a [`RustBackend`] comes to be: over a server it starts itself, or over a client
//! `tddy-lsp` already runs. Both take the filesystem port from their caller.

use super::*;

impl RustBackend {
    pub fn new(
        binary: impl Into<PathBuf>,
        cargo_home: impl Into<PathBuf>,
        rustup_home: impl Into<PathBuf>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self {
            binary: binary.into(),
            cargo_home: cargo_home.into(),
            rustup_home: rustup_home.into(),
            server: None,
            bridge: None,
            next_id: 0,
            environment: String::from("<server not started>"),
            chatter: ServerChatter::default(),
            fs,
            cancel: CancellationToken::new(),
            progress: discard(),
            trace: discard_line,
            indexed: false,
            unresolved_token: None,
            doc_version: 1,
            claimed: Vec::new(),
            opened: Vec::new(),
            projection: projection::PlanProjection::default(),
            staged_projection: Vec::new(),
            root: None,
            document_language: RUST_LANGUAGE.as_str().to_string(),
            spawns: SpawnRecorder::discard(),
            wait_heartbeat: WAIT_HEARTBEAT,
            silence_bounds: SilenceBounds::default(),
        }
    }

    /// Attach to an already-initialized rust-analyzer session from `tddy-lsp`.
    ///
    /// No child process is spawned; [`LspClientBridge`] forwards requests through the shared
    /// client via `Handle::current().block_on`.
    ///
    /// `cancel` is the caller's own token where it has one — a host serving requests takes it from
    /// the task it is serving. `None` says nothing but readiness will end a wait, which is what a
    /// single-shot caller whose process *is* the operation means; [`RustBackend::with_cancellation`]
    /// attaches one to a backend built elsewhere.
    pub fn from_lsp_client(
        client: Arc<LspClient>,
        cancel: Option<CancellationToken>,
        progress: ProgressSink,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self {
            binary: PathBuf::new(),
            cargo_home: PathBuf::new(),
            rustup_home: PathBuf::new(),
            server: None,
            bridge: Some(LspClientBridge::new(
                client,
                cancel.clone().unwrap_or_default(),
            )),
            next_id: 0,
            environment: String::from("external tddy-lsp client"),
            chatter: ServerChatter::default(),
            fs,
            cancel: cancel.unwrap_or_default(),
            progress,
            trace: discard_line,
            indexed: false,
            unresolved_token: None,
            doc_version: 1,
            claimed: Vec::new(),
            opened: Vec::new(),
            projection: projection::PlanProjection::default(),
            staged_projection: Vec::new(),
            root: None,
            document_language: RUST_LANGUAGE.as_str().to_string(),
            spawns: SpawnRecorder::discard(),
            wait_heartbeat: WAIT_HEARTBEAT,
            silence_bounds: SilenceBounds::default(),
        }
    }
}
