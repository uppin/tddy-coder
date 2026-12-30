//! A tool as a host satisfies it — the value a resolution produces.

use std::path::PathBuf;

use super::NetworkSection;

/// A tool as this host satisfies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTool {
    pub id: String,
    /// The name the binary is reachable by on a jail's `PATH` (the definition's `binary.command`).
    pub command: String,
    /// The binary file, canonical — never a symlink, never a directory.
    pub binary: PathBuf,
    /// The definition's extra `reads`.
    pub reads: Vec<PathBuf>,
    /// The definition's `network:` section, carried so a tool set's egress can be lowered from its
    /// resolution alone (`#agent-tools 3/12`).
    pub network: NetworkSection,
}
