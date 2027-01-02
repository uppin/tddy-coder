//! Reusable language-server (LSP) support.
//!
//! Runs a language server (rust-analyzer first, any LSP thereafter) as a long-running
//! a [`Tasks`] task, reused across build targets and keyed by
//! [`LspKey`](registry::LspKey) = (workspace root, language). The server for a target is
//! chosen from the target's type via [`language_for_target_type`](allowlist::language_for_target_type),
//! gated by an [`LspAllowList`](allowlist::LspAllowList). This crate holds only the LSP
//! mechanics — it has no dependency on `tddy-build` or `tddy-core`; the binaries bind the
//! domain types to this registry (mirroring the `BuildExecutor` extension pattern).

// The interface: the `tddy_lsp_api` crate, built from the `api/` directory beside this file.
pub use tddy_lsp_api::api;

pub mod allowlist;
pub mod client;
pub mod error;
pub mod protocol;
pub mod registry;
pub mod root_settings;
pub mod server_body;
pub mod spawn_observer;
mod stderr_tail;

pub use allowlist::{
    language_for_target_type, rust_analyzer_environment, rust_analyzer_settings, LanguageId,
    LaunchSpec, LspAllowList,
};
pub use client::{
    ActivityHook, Diagnostic, ExecutedCommand, Location, LspClient, NotificationEvent,
    NotificationStream, Position, Range, ResponseError, SymbolInfo,
};
pub use error::LspError;
pub use registry::{DocumentSource, LspKey, LspRegistry, LspService};
pub use root_settings::{RootSettings, RootSettingsSource};
pub use server_body::LspServerBody;
pub use spawn_observer::{
    OperationContext, ProcessOutcome, ProcessStart, ProcessToken, SpawnObserver,
};
pub use tddy_lsp_api::api::{LspQueries, LspServers};
