//! The tool-host port's contract: what a module may know of the host a tool resolves against,
//! without depending on the crate that resolves or runs tools.
//!
//! [`ToolHost`] is the port: the environment, the `PATH` and the file questions a tool's binary
//! resolution is answered from. [`TargetBinary`] is the value [`ToolHost::target_output`] is
//! asked about. Nothing here resolves a tool: the resolution and the process host
//! ([`tddy_actions::tool::ProcessToolHost`]) stay in `tddy-actions`, which re-exports both, and a
//! test declares its own host over the same port (`tddy-actions-testing`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A binary that another build target produces: `target`'s declared output at `path`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetBinary {
    /// The producing build target's id (`tools:stamp-build`).
    pub target: String,
    /// The output path, relative to the repository root, as that target declares it.
    pub path: String,
}

/// The environment a tool resolves against. Production uses the daemon's own process
/// ([`tddy_actions::tool::ProcessToolHost`]); tests inject a fixture so resolution is
/// host-independent.
pub trait ToolHost: Send + Sync {
    /// The value of an environment variable, if set and non-empty.
    fn env_var(&self, name: &str) -> Option<String>;
    /// The directories of `PATH`, in search order.
    fn path_dirs(&self) -> Vec<PathBuf>;
    /// Whether `path` is an existing regular file with an execute bit set.
    fn is_executable_file(&self, path: &Path) -> bool;
    /// `path` with every symlink resolved.
    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf>;
    /// Where `binary`'s producing target put its output on this host, once that target has built
    /// (`#agent-tools 4/12`). Only a host that knows a build graph — `tddy-build`'s executor —
    /// answers; every other host has no targets, and a tool naming one is unresolvable there.
    fn target_output(&self, binary: &TargetBinary) -> Option<PathBuf> {
        let _ = binary;
        None
    }
}
