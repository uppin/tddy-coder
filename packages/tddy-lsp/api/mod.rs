//! The interface of `tddy-lsp`: the values a language server is named, launched and answered with,
//! and the ports its running servers are reached through.

pub mod allowlist;
pub mod error;
pub mod root_settings;
pub mod servers;
pub mod types;
pub mod workspace;

pub use allowlist::{
    language_for_target_type, rust_analyzer_environment, rust_analyzer_settings, LanguageId,
    LaunchSpec, LspAllowList,
};
pub use error::LspError;
pub use root_settings::{RootSettings, RootSettingsSource};
pub use servers::{DocumentDiagnostics, LspQueries, LspServers};
pub use types::{Diagnostic, Location, Position, Range, ResponseError, SymbolInfo};
pub use workspace::{workspace_root_for_on, workspace_root_within_on, DocumentSource, LspKey};
