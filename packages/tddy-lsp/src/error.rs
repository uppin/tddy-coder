//! Error type for the LSP subsystem.

/// Failures raised while selecting, spawning, or talking to a language server.
#[derive(Debug, thiserror::Error)]
pub enum LspError {
    /// The requested language is not present in the allow-list — no server is spawned.
    #[error("language not allowed: {0}")]
    LanguageNotAllowed(String),

    /// The configured server program could not be found (e.g. not on PATH).
    ///
    /// Raised when spawning the program fails with `NotFound`; carries `"<program>: <os error>"`.
    #[error("language server not found: {0}")]
    ServerNotFound(String),

    /// A server this crate spawned never came up: it could not be spawned for a reason other than
    /// being absent, it exited before the `initialize` handshake completed, or the handshake failed.
    ///
    /// Distinct from [`LspError::ServerExited`], which is a server that came up and later went away.
    #[error("language server `{program}` did not start: {reason}")]
    ServerNotStarted {
        /// The program as the launch spec names it, verbatim.
        program: String,
        /// Why it never came up.
        reason: String,
    },

    /// The server sent a malformed or unexpected JSON-RPC message.
    #[error("lsp protocol error: {0}")]
    Protocol(String),

    /// A request did not receive a response within the timeout.
    #[error("lsp request timed out")]
    Timeout,

    /// The server answered the request with a JSON-RPC `error` instead of a `result`.
    ///
    /// The code is the server's own, and callers dispatch on it: rust-analyzer's
    /// `ContentModified` (-32801) means "ask again" rather than "this failed", and a caller
    /// that cannot tell the two apart either retries forever or gives up on a live server.
    #[error("lsp server error {code}: {message}")]
    Server { code: i64, message: String },

    /// The server went away before the request was answered, or before it could be asked. Carries
    /// what happened to it: how it exited and the last of what it wrote to stderr.
    #[error("lsp server exited: {0}")]
    ServerExited(String),

    /// The caller abandoned the request before the server answered it.
    ///
    /// Distinct from [`LspError::Timeout`]: nothing about the server is known to be wrong, and a
    /// caller that treats this as a failed request would report its own `^C` as a broken server.
    #[error("lsp request abandoned")]
    Abandoned,

    /// A document-sync notification named a URI this client has not opened.
    ///
    /// A caller error rather than a server one: there is no version sequence to continue, and
    /// silently dropping the notification would make the caller's edit disappear.
    #[error("document not open: {0}")]
    DocumentNotOpen(String),

    /// An underlying I/O failure.
    #[error("io error: {0}")]
    Io(String),
}
