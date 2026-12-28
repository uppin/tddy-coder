//! The sandbox's host-effect ports: what a caller that assembles or drives a jail needs from the
//! host, named here so a deep module reaches them without depending on the crate that implements
//! them. Each trait is implemented by `tddy-sandbox`'s implementation (`SandboxEffects`) and
//! injected by a wiring crate (`tddy-daemon`, `tddy-sandbox-app`); a caller takes the trait, never
//! the implementation.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;

use super::builder::{CopySpec, SecretSpec, SymlinkSpec};
use super::{ContextManifest, ContextReach, ReadSpec, SubagentReplacement};

/// Materialises a plan's [`CopySpec`]s, [`SymlinkSpec`]s and secrets into the jail tree just
/// before spawn. Both platform backends run it; the wiring that drives a spawn injects it.
pub trait PlanMaterializer: Send + Sync {
    /// Copy each [`CopySpec`] into the jail tree. Missing sources are skipped when `optional`.
    fn copies(&self, fs: &dyn Fs, copies: &[CopySpec]) -> Result<(), String>;

    /// Create each [`SymlinkSpec`] inside the jail tree (parent dirs created as needed).
    fn symlinks(&self, fs: &dyn Fs, symlinks: &[SymlinkSpec]) -> Result<(), String>;

    /// Write each secret value to `scratch_dir/.secrets/<env_name>` at mode `0600`.
    fn secrets(
        &self,
        fs: &dyn Fs,
        secrets: &[SecretSpec],
        scratch_dir: &Path,
    ) -> Result<(), String>;
}

/// Probes what executing a host binary reads on this host: the OS baseline plus the ancestor and
/// library reads the binary's own loading resolves through. What a jail must grant so the binary
/// it holds runs.
pub trait ExecReadProbe: Send + Sync {
    /// Read grants for executing a host binary: OS baseline, optional toolchain dirs, and the
    /// binary's dependency reads.
    fn process_exec_reads(&self, binary: &Path) -> Vec<ReadSpec>;

    /// The binary's own read grants: its enclosing directory, and on macOS the dependencies
    /// `otool -L` names.
    fn binary_exec_reads(&self, binary: &Path) -> Vec<ReadSpec>;
}

/// Builds a managed-codebase context directory and copies trees through the filesystem port. What
/// a jail's context directory is filled from, and how a directory tree is copied with its links
/// kept whole.
pub trait ContextDirBuilder: Send + Sync {
    /// Recursively copy a file or directory tree, following symlinks with cycle detection.
    fn copy_tree(&self, fs: &dyn Fs, src: &Path, dst: &Path) -> anyhow::Result<()>;

    /// Fill `dest` — the caller's, a directory it holds and drops — with everything `globs` names
    /// out of `source_dir`, the managed-codebase preamble leading `CLAUDE.md` and `AGENTS.md`.
    fn create_context_dir(
        &self,
        git: &GitProgram,
        fs: &dyn Fs,
        dest: &Path,
        source_dir: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()>;

    /// Like [`ContextDirBuilder::create_context_dir`], but the preamble names each entry in
    /// `replacements` next to the exec tools it replaces for this session.
    fn create_context_dir_with_subagent(
        &self,
        git: &GitProgram,
        fs: &dyn Fs,
        dest: &Path,
        source_dir: &Path,
        replacements: &[SubagentReplacement<'_>],
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()>;
}

/// The context tree of a worktree: its manifest, the reach of a path through its links, and the
/// writes, links and staleness markers a continuous re-sync applies. The walk and the link rules
/// are the rules library's; what a caller injects is the walking and the writing.
pub trait ContextTree: Send + Sync {
    /// Manifest a worktree's context files under its glob allow-list, to `max_bytes` in total.
    fn manifest(
        &self,
        git: &GitProgram,
        fs: &dyn Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
        max_bytes: u64,
    ) -> anyhow::Result<ContextManifest>;

    /// Which context paths the worktree reaches, through its links included.
    fn reach(
        &self,
        git: &GitProgram,
        fs: &dyn Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<ContextReach>;

    /// Create the link `link_rel` (relative to its context directory's root `link_path` names)
    /// pointing at `target_rel`.
    fn link(
        &self,
        fs: &dyn Fs,
        link_path: &Path,
        link_rel: &str,
        target_rel: &str,
    ) -> std::io::Result<()>;

    /// Resolve the file a write of `rel_path` lands on, guarding against travelling links.
    fn prepare_write(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        rel_path: &str,
    ) -> std::io::Result<PathBuf>;

    /// Mark `context_dir`'s guidance files stale — the drift warning a failed re-sync leaves.
    fn mark_stale(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()>;

    /// Withdraw the staleness warning after a re-sync succeeds.
    fn clear_stale(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()>;
}

/// The sandbox's host effects as the wiring injects them: one handle carrying each port's
/// implementation, built once by the composition root and passed down whole.
#[derive(Clone)]
pub struct SandboxPorts {
    /// The plan materialiser the spawn backends run just before spawn.
    pub materializer: Arc<dyn PlanMaterializer>,
    /// The exec-read probe a jail's reads are lowered from.
    pub probe: Arc<dyn ExecReadProbe>,
    /// The context-dir builder a jail's context directory is filled from.
    pub context_dirs: Arc<dyn ContextDirBuilder>,
    /// The context tree a continuous re-sync walks and writes through.
    pub context_tree: Arc<dyn ContextTree>,
}
