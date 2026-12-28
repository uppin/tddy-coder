//! The sandbox host-effect ports' implementation: one stateless effect struct the wiring builds
//! and injects. Every method is the like-named free function of this crate, unchanged — this file
//! only puts them behind the `:api`'s traits, so a caller that may not depend on this crate still
//! reaches them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;

use crate::context_dir::{
    clear_context_stale_on, copy_tree_on, fill_context_dir_on, mark_context_stale_on,
};
use crate::context_manifest::context_manifest_of_worktree_on;
use crate::context_manifest::links::{create_context_link_on, prepare_context_write_on};
use crate::context_manifest::walk::context_reach_on;
use crate::exec_reads::{binary_exec_reads, process_exec_reads};
use crate::materialize::{materialize_copies_on, materialize_secrets_on, materialize_symlinks_on};
use tddy_sandbox_contract::ports::{
    ContextDirBuilder, ContextTree, ExecReadProbe, PlanMaterializer, SandboxPorts,
};

/// The sandbox's host effects: the one implementation of every port in
/// [`crate::api::ports`](crate::api::ports), injected by a wiring crate (`tddy-daemon`,
/// `tddy-sandbox-app`) and never built by a caller of the `:api`.
#[derive(Default)]
pub struct SandboxEffects;

impl SandboxEffects {
    /// The ports as one handle, each field this same implementation behind its trait.
    pub fn ports(self: &Arc<Self>) -> SandboxPorts {
        SandboxPorts {
            materializer: self.clone(),
            probe: self.clone(),
            context_dirs: self.clone(),
            context_tree: self.clone(),
        }
    }
}

impl PlanMaterializer for SandboxEffects {
    fn copies(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        copies: &[crate::CopySpec],
    ) -> Result<(), String> {
        materialize_copies_on(fs, copies)
    }

    fn symlinks(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        symlinks: &[crate::SymlinkSpec],
    ) -> Result<(), String> {
        materialize_symlinks_on(fs, symlinks)
    }

    fn secrets(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        secrets: &[crate::SecretSpec],
        scratch_dir: &Path,
    ) -> Result<(), String> {
        materialize_secrets_on(fs, secrets, scratch_dir)
    }
}

impl ExecReadProbe for SandboxEffects {
    fn process_exec_reads(&self, binary: &Path) -> Vec<crate::ReadSpec> {
        process_exec_reads(binary)
    }

    fn binary_exec_reads(&self, binary: &Path) -> Vec<crate::ReadSpec> {
        binary_exec_reads(binary)
    }
}

impl ContextDirBuilder for SandboxEffects {
    fn copy_tree(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        src: &Path,
        dst: &Path,
    ) -> anyhow::Result<()> {
        copy_tree_on(fs, src, dst)
    }

    fn create_context_dir(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        dest: &Path,
        source_dir: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        fill_context_dir_on(git, fs, dest, source_dir, &[], globs, guidance_files)
    }

    fn create_context_dir_with_subagent(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        dest: &Path,
        source_dir: &Path,
        replacements: &[crate::SubagentReplacement<'_>],
        allowed: crate::ContextAllowList<'_>,
    ) -> anyhow::Result<()> {
        let crate::ContextAllowList {
            globs,
            guidance_files,
        } = allowed;
        fill_context_dir_on(
            git,
            fs,
            dest,
            source_dir,
            replacements,
            globs,
            guidance_files,
        )
    }
}

impl ContextTree for SandboxEffects {
    fn manifest(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
        max_bytes: u64,
    ) -> anyhow::Result<crate::ContextManifest> {
        context_manifest_of_worktree_on(git, fs, root, globs, guidance_files, max_bytes)
    }

    fn reach(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<crate::ContextReach> {
        context_reach_on(git, fs, root, globs, guidance_files)
    }

    fn link(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        link_path: &Path,
        link_rel: &str,
        target_rel: &str,
    ) -> std::io::Result<()> {
        create_context_link_on(fs, link_path, link_rel, target_rel)
    }

    fn prepare_write(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        context_dir: &Path,
        rel_path: &str,
    ) -> std::io::Result<PathBuf> {
        prepare_context_write_on(fs, context_dir, rel_path)
    }

    fn mark_stale(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        mark_context_stale_on(fs, context_dir, guidance_files)
    }

    fn clear_stale(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        clear_context_stale_on(fs, context_dir, guidance_files)
    }
}
