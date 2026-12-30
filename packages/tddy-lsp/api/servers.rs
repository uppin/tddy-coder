//! The ports a caller reaches running language servers through.

use std::sync::Arc;

use crate::api::error::LspError;
use crate::api::types::{Diagnostic, Location, Position, SymbolInfo};
use crate::api::workspace::{DocumentSource, LspKey};

/// The queries a running server answers.
#[async_trait::async_trait]
pub trait LspQueries: Send + Sync {
    /// Diagnostics for a document.
    async fn diagnostics(&self, uri: &str) -> Result<Vec<Diagnostic>, LspError>;

    /// Workspace-wide diagnostics, one `(uri, diagnostics)` group per reported document.
    async fn workspace_diagnostics(&self) -> Result<Vec<(String, Vec<Diagnostic>)>, LspError>;

    /// Go-to-definition at a position.
    async fn definition(&self, uri: &str, pos: Position) -> Result<Vec<Location>, LspError>;

    /// Find-references at a position.
    async fn references(&self, uri: &str, pos: Position) -> Result<Vec<Location>, LspError>;

    /// Hover markdown at a position, if any.
    async fn hover(&self, uri: &str, pos: Position) -> Result<Option<String>, LspError>;

    /// Document symbols for a file.
    async fn symbols(&self, uri: &str) -> Result<Vec<SymbolInfo>, LspError>;

    /// Workspace symbol search.
    async fn workspace_symbols(&self, query: &str) -> Result<Vec<SymbolInfo>, LspError>;
}

/// The running servers, one per workspace root and language.
#[async_trait::async_trait]
pub trait LspServers: Send + Sync {
    /// The server for `key`, started if none is running.
    async fn get_or_spawn(&self, key: LspKey) -> Result<Arc<dyn LspQueries>, LspError>;

    /// The server for `key`, told of each of `srcs` as a document.
    async fn bind_target(
        &self,
        key: LspKey,
        srcs: &[DocumentSource],
    ) -> Result<Arc<dyn LspQueries>, LspError>;
}

/// What a caller does with a running server to read the diagnostics of a text it announces itself,
/// rather than the text on disk.
#[async_trait::async_trait]
pub trait DocumentDiagnostics: Send + Sync {
    /// The server's `initialize` result, as it answered the handshake.
    fn handshake(&self) -> serde_json::Value;

    /// Announce `text` as the current contents of `uri`, opening the document if need be.
    async fn sync_document(&self, uri: &str, language_id: &str, text: &str)
        -> Result<(), LspError>;

    /// Ask the server for a document's diagnostics, so the answer is for the text last announced.
    async fn pull_diagnostics(&self, uri: &str) -> Result<Vec<Diagnostic>, LspError>;

    /// Close an open document.
    async fn did_close(&self, uri: &str) -> Result<(), LspError>;
}
