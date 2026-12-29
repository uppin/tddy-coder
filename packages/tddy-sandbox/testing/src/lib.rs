//! The sandbox host-effect ports' one test fixture: [`a_sandbox_ports`] builds a `SandboxPorts`
//! whose answers match the real implementation on this host for the plans and worktrees a test
//! builds.
//!
//! What the fixture answers faithfully, over the filesystem and git ports the caller hands it: the
//! copies, symlinks and secrets a plan names, the OS read baseline plus a binary's enclosing
//! directory, a tree copy that follows symlinks with cycle detection, the allow-listed files of a
//! worktree with no travelling links and no git-ignored paths, and a re-sync's links and staleness
//! markers. What it does not answer is the real git-aware walk — travelling links, git-ignore
//! withholding, the manifest and reach of a worktree that has them. A suite that asserts those
//! names the real implementation and lives in a wiring-tests package; its fixture panics and names
//! that, so nothing silently answers with less.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_fs_contract::{Fs, FsKind};
use tddy_git_exec_contract::GitProgram;
use tddy_sandbox_contract::ports::{
    ContextDirBuilder, ContextTree, ExecReadProbe, PlanMaterializer, SandboxPorts,
};
use tddy_sandbox_rules::{
    managed_codebase_preamble, matches_context_globs, normalize_context_path, prepend_preamble,
    relative_link_target, system_baseline_reads, with_stale_marker, without_stale_marker,
    ContextEntry, ContextManifest, ContextReach, ReadReason, ReadSpec, SubagentReplacement,
    CONTEXT_EXCLUDE_GLOBS, CONTEXT_SECRET_GLOBS,
};

/// The ports as one handle, every field this fixture behind its trait.
pub fn a_sandbox_ports() -> SandboxPorts {
    let fx = Arc::new(Fixture);
    SandboxPorts {
        materializer: fx.clone(),
        probe: fx.clone(),
        context_dirs: fx.clone(),
        context_tree: fx,
    }
}

/// The one fixture type; every port's answers live on it.
pub struct Fixture;

impl PlanMaterializer for Fixture {
    fn copies(
        &self,
        fs: &dyn Fs,
        copies: &[tddy_sandbox_contract::CopySpec],
    ) -> Result<(), String> {
        for c in copies {
            if !fs.exists(&c.src) {
                if c.optional {
                    continue;
                }
                return Err(format!("copy source missing: {}", c.src.display()));
            }
            if let Some(parent) = c.dest.parent() {
                fs.create_dir_all(parent)
                    .map_err(|e| format!("create copy dest dir {}: {e}", parent.display()))?;
            }
            fs.copy(&c.src, &c.dest)
                .map_err(|e| format!("copy {} -> {}: {e}", c.src.display(), c.dest.display()))?;
            if let Some(mode) = c.mode {
                fs.set_mode(&c.dest, mode)
                    .map_err(|e| format!("chmod {}: {e}", c.dest.display()))?;
            }
        }
        Ok(())
    }

    fn symlinks(
        &self,
        fs: &dyn Fs,
        symlinks: &[tddy_sandbox_contract::SymlinkSpec],
    ) -> Result<(), String> {
        for s in symlinks {
            if let Some(parent) = s.link.parent() {
                fs.create_dir_all(parent)
                    .map_err(|e| format!("create symlink dir {}: {e}", parent.display()))?;
            }
            let _ = fs.remove_file(&s.link);
            create_symlink(&s.target, &s.link).map_err(|e| {
                format!(
                    "symlink {} -> {}: {e}",
                    s.link.display(),
                    s.target.display()
                )
            })?;
        }
        Ok(())
    }

    fn secrets(
        &self,
        fs: &dyn Fs,
        secrets: &[tddy_sandbox_contract::SecretSpec],
        scratch_dir: &Path,
    ) -> Result<(), String> {
        if secrets.is_empty() {
            return Ok(());
        }
        let dir = scratch_dir.join(".secrets");
        fs.create_dir_all(&dir)
            .map_err(|e| format!("create secrets dir {}: {e}", dir.display()))?;
        fs.set_mode(&dir, 0o700)
            .map_err(|e| format!("chmod {}: {e}", dir.display()))?;
        for sec in secrets {
            let value = match &sec.source {
                tddy_sandbox_contract::SecretSource::Value(v) => v.clone(),
                tddy_sandbox_contract::SecretSource::HostFile(path) => fs
                    .read_to_string(path)
                    .map_err(|e| format!("read secret file {}: {e}", path.display()))?,
            };
            let dest = dir.join(&sec.env_name);
            fs.write(&dest, value.as_bytes())
                .map_err(|e| format!("write secret {}: {e}", dest.display()))?;
            fs.set_mode(&dest, 0o600)
                .map_err(|e| format!("chmod {}: {e}", dest.display()))?;
        }
        Ok(())
    }
}

impl ExecReadProbe for Fixture {
    fn process_exec_reads(&self, binary: &Path) -> Vec<ReadSpec> {
        let mut reads = system_baseline_reads();
        reads.extend(self.binary_exec_reads(binary));
        reads
    }

    fn binary_exec_reads(&self, binary: &Path) -> Vec<ReadSpec> {
        // What the real probe answers on this host: the binary's enclosing directory, executable.
        // The macOS dependency reads (`otool -L`) are the real implementation's, not this
        // fixture's — a suite that asserts them runs against the real ports.
        binary
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|parent| vec![ReadSpec::subpath(parent, ReadReason::BinaryDeps).executable()])
            .unwrap_or_default()
    }
}

impl ContextDirBuilder for Fixture {
    fn copy_tree(&self, fs: &dyn Fs, src: &Path, dst: &Path) -> anyhow::Result<()> {
        copy_tree_inner(fs, src, dst, None, &mut std::collections::HashSet::new())
    }

    fn create_context_dir(
        &self,
        _git: &GitProgram,
        fs: &dyn Fs,
        dest: &Path,
        source_dir: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        fill(fs, dest, source_dir, &[], globs, guidance_files)
    }

    fn create_context_dir_with_subagent(
        &self,
        _git: &GitProgram,
        fs: &dyn Fs,
        dest: &Path,
        source_dir: &Path,
        replacements: &[SubagentReplacement<'_>],
        allowed: tddy_sandbox_contract::ports::ContextAllowList<'_>,
    ) -> anyhow::Result<()> {
        let tddy_sandbox_contract::ports::ContextAllowList {
            globs,
            guidance_files,
        } = allowed;
        fill(fs, dest, source_dir, replacements, globs, guidance_files)
    }
}

/// Fill `dest` with the worktree's allow-listed files, the managed-codebase preamble leading the
/// guidance files. The simple walk: no travelling links, no git-ignore withholding — a worktree
/// that has them is the real walk's, and its suites run against the real ports.
fn fill(
    fs: &dyn Fs,
    dest: &Path,
    source_dir: &Path,
    replacements: &[SubagentReplacement<'_>],
    globs: &[&str],
    guidance_files: &[PathBuf],
) -> anyhow::Result<()> {
    fs.create_dir_all(dest)?;
    let mut copied: Vec<String> = Vec::new();
    for file in walk_files(fs, source_dir)? {
        let Ok(rel_path) = file.strip_prefix(source_dir) else {
            continue;
        };
        let slashed = rel_path.to_string_lossy().replace('\\', "/");
        let Some(rel) = normalize_context_path(&slashed) else {
            continue;
        };
        if is_withheld(&rel) {
            continue;
        }
        if !matches_context_globs(&rel, globs)
            && !guidance_files
                .iter()
                .any(|g| normalize_context_path(&g.to_string_lossy()) == Some(rel.to_owned()))
        {
            continue;
        }
        let target = dest.join(&slashed);
        if let Some(parent) = target.parent() {
            fs.create_dir_all(parent)?;
        }
        fs.copy(&file, &target)?;
        ensure_owner_writable(fs, &target)?;
        copied.push(rel);
    }
    let preamble = managed_codebase_preamble(replacements, guidance_files);
    for filename in guidance_files {
        let dest_file = dest.join(filename);
        let body = if fs.exists(&dest_file) {
            fs.read_to_string(&dest_file)?
        } else {
            String::new()
        };
        fs.write(&dest_file, prepend_preamble(&preamble, &body).as_bytes())?;
        let _ = copied;
    }
    Ok(())
}

fn is_withheld(rel: &str) -> bool {
    CONTEXT_EXCLUDE_GLOBS
        .iter()
        .chain(CONTEXT_SECRET_GLOBS.iter())
        .any(|g| matches_context_globs(rel, std::slice::from_ref(g)))
}

/// The fixture's simple walk: every non-hidden-by-withholding file under `root`, allow-listed or
/// a guidance file, with its size. No travelling links and no git-ignore withholding — a worktree
/// that has them is the real walk's, and the suites asserting those run over the real ports.
fn simple_walk(
    fs: &dyn Fs,
    root: &Path,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> anyhow::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    for file in walk_files(fs, root)? {
        let Ok(rel_path) = file.strip_prefix(root) else {
            continue;
        };
        let slashed = rel_path.to_string_lossy().replace('\\', "/");
        let Some(rel) = normalize_context_path(&slashed) else {
            continue;
        };
        if is_withheld(&rel) {
            continue;
        }
        let is_guidance = guidance_files
            .iter()
            .any(|g| normalize_context_path(&g.to_string_lossy()).as_deref() == Some(rel.as_str()));
        if !matches_context_globs(&rel, globs) && !is_guidance {
            continue;
        }
        let size = fs.metadata(&file).map(|m| m.len).unwrap_or(0);
        if size > max_bytes {
            continue;
        }
        out.push((rel, size));
    }
    Ok(out)
}

fn walk_files(fs: &dyn Fs, dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs.read_dir(&d)? {
            let kind = fs.metadata(&entry).map(|m| m.kind).unwrap_or(FsKind::File);
            if kind == FsKind::Dir {
                stack.push(entry);
            } else if kind == FsKind::File {
                out.push(entry);
            }
        }
    }
    Ok(out)
}

fn ensure_owner_writable(fs: &dyn Fs, path: &Path) -> anyhow::Result<()> {
    let mode = fs.metadata_follow(path)?.mode.unwrap_or(0);
    if mode & 0o200 == 0 {
        fs.set_mode(path, mode | 0o200)?;
    }
    Ok(())
}

impl ContextTree for Fixture {
    fn manifest(
        &self,
        _git: &GitProgram,
        fs: &dyn Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
        max_bytes: u64,
    ) -> anyhow::Result<ContextManifest> {
        Ok(ContextManifest::from_entries(
            simple_walk(fs, root, globs, guidance_files, max_bytes)?
                .into_iter()
                .map(|(rel, size)| ContextEntry {
                    rel_path: rel,
                    sha256: tddy_sandbox_rules::sha256_hex(b""),
                    size_bytes: size,
                    symlink_target: None,
                })
                .collect(),
        ))
    }

    fn reach(
        &self,
        _git: &GitProgram,
        fs: &dyn Fs,
        root: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<ContextReach> {
        Ok(ContextReach::of(
            Vec::new(),
            simple_walk(fs, root, globs, guidance_files, u64::MAX)?
                .into_iter()
                .map(|(rel, _)| (rel, String::new()))
                .collect(),
        ))
    }

    fn link(
        &self,
        fs: &dyn Fs,
        link_path: &Path,
        link_rel: &str,
        target_rel: &str,
    ) -> std::io::Result<()> {
        let relative = relative_link_target(link_rel, target_rel);
        create_symlink(Path::new(&relative), &link_path.join(link_rel))?;
        let _ = fs;
        Ok(())
    }

    fn prepare_write(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        rel_path: &str,
    ) -> std::io::Result<PathBuf> {
        let rel = normalize_context_path(rel_path).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("context path escapes its directory: {rel_path}"),
            )
        })?;
        let dest = context_dir.join(rel);
        if let Some(parent) = dest.parent() {
            fs.create_dir_all(parent)?;
        }
        Ok(dest)
    }

    fn mark_stale(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        rewrite_preamble_files(fs, context_dir, guidance_files, with_stale_marker)
    }

    fn clear_stale(
        &self,
        fs: &dyn Fs,
        context_dir: &Path,
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<()> {
        rewrite_preamble_files(fs, context_dir, guidance_files, without_stale_marker)
    }
}

fn rewrite_preamble_files(
    fs: &dyn Fs,
    context_dir: &Path,
    guidance_files: &[PathBuf],
    rewrite: impl Fn(&str) -> String,
) -> anyhow::Result<()> {
    for filename in guidance_files {
        let path = context_dir.join(filename);
        if !fs.exists(&path) {
            continue;
        }
        let content = fs.read_to_string(&path)?;
        let rewritten = rewrite(&content);
        if rewritten != content {
            fs.write(&path, rewritten.as_bytes())?;
        }
    }
    Ok(())
}

fn copy_tree_inner(
    fs: &dyn Fs,
    src: &Path,
    dst: &Path,
    root: Option<&Path>,
    visited: &mut std::collections::HashSet<PathBuf>,
) -> anyhow::Result<()> {
    let meta = fs.metadata(src)?;
    if meta.kind == FsKind::Symlink {
        let target = read_link(src)?;
        let resolved = if target.is_absolute() {
            target
        } else {
            src.parent()
                .ok_or_else(|| anyhow::anyhow!("symlink without parent: {}", src.display()))?
                .join(target)
        };
        let canonical = fs.canonicalize(&resolved).unwrap_or(resolved);
        if let Some(root) = root {
            if !canonical.starts_with(root) {
                return Ok(());
            }
        }
        if !visited.insert(canonical.clone()) {
            return Ok(());
        }
        return copy_tree_inner(fs, &canonical, dst, root, visited);
    }
    if meta.kind == FsKind::Dir {
        fs.create_dir_all(dst)?;
        for entry in fs.read_dir(src)? {
            let name = entry
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_default();
            copy_tree_inner(fs, &entry, &dst.join(name), root, visited)?;
        }
        Ok(())
    } else if meta.kind == FsKind::File {
        if let Some(parent) = dst.parent() {
            fs.create_dir_all(parent)?;
        }
        fs.copy(src, dst)?;
        Ok(())
    } else {
        Ok(())
    }
}

fn read_link(path: &Path) -> anyhow::Result<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let c_path = std::ffi::CString::new(path.as_os_str().as_bytes())
            .map_err(|_| anyhow::anyhow!("path contains NUL: {}", path.display()))?;
        let mut buffer = vec![0u8; 4096];
        let length =
            unsafe { libc::readlink(c_path.as_ptr(), buffer.as_mut_ptr().cast(), buffer.len()) };
        if length < 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        buffer.truncate(length as usize);
        Ok(PathBuf::from(
            <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(buffer),
        ))
    }
    #[cfg(not(unix))]
    {
        anyhow::bail!("symlinks unsupported on this platform: {}", path.display())
    }
}

fn create_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt as _;
        let c_target = std::ffi::CString::new(target.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidFilename, "target contains NUL")
        })?;
        let c_link = std::ffi::CString::new(link.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidFilename, "link contains NUL")
        })?;
        if unsafe { libc::symlink(c_target.as_ptr(), c_link.as_ptr()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let _ = (target, link);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "symlinks unsupported on this platform",
        ))
    }
}
