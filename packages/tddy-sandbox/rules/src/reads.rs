//! The read-grant vocabulary of a sandbox plan, and the OS baseline every confined CLI needs.
//!
//! Pure: a `ReadSpec` names a host path and how it may be read; nothing here touches the
//! filesystem or spawns anything.

/// How a read rule matches paths. An enum (not a `recursive: bool`) because SBPL genuinely needs a
/// regex rule for the PTY slave devices (`^/dev/ttys[0-9]+$`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReadKind {
    /// Recursive subtree (`(subpath ...)`).
    Subpath,
    /// A single path (`(literal ...)`).
    Literal,
    /// A regex over absolute paths (`(regex #"...")`).
    Regex(String),
    /// A single path, readable only as *metadata* (`(allow file-read-metadata (literal ...))`).
    ///
    /// What path resolution needs and nothing more. Resolving `/a/b/checkout` has the kernel look
    /// up `/a`, then `/a/b` — an `lstat` of each, not a read of either. A [`Literal`] grant would
    /// serve that too, but `file-read*` on a directory also permits listing its entries, so it
    /// would hand over the names of everything beside the path being resolved. This grant does not.
    ///
    /// [`Literal`]: ReadKind::Literal
    Metadata,
}

/// Provenance of a read rule — auditable, drives discovery labels and the spawn manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadReason {
    /// `(literal "/")` — dyld4 CacheFinder reads the root node to locate the shared cache.
    DyldRoot,
    SystemLibs,
    Toolchain,
    BinaryDeps,
    OsCaches,
    UserConfig,
    Pty,
    Custom,
}

/// A read (and optionally exec) grant for a single host path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadSpec {
    /// Host path the grant is for.
    pub host: std::path::PathBuf,
    /// Optional remap to a different path inside the jail (Linux bind only; `None` = same path).
    pub jail: Option<std::path::PathBuf>,
    pub kind: ReadKind,
    /// Also grant `process-exec*` (macOS) / drop `MS_NOEXEC` (Linux).
    pub exec: bool,
    pub reason: ReadReason,
}

impl ReadSpec {
    /// A recursive read grant for a subtree.
    pub fn subpath(host: impl Into<std::path::PathBuf>, reason: ReadReason) -> Self {
        Self {
            host: host.into(),
            jail: None,
            kind: ReadKind::Subpath,
            exec: false,
            reason,
        }
    }

    /// A read grant for a single path.
    pub fn literal(host: impl Into<std::path::PathBuf>, reason: ReadReason) -> Self {
        Self {
            host: host.into(),
            jail: None,
            kind: ReadKind::Literal,
            exec: false,
            reason,
        }
    }

    /// A grant to *resolve* a path without reading what is at it — see [`ReadKind::Metadata`].
    pub fn metadata(host: impl Into<std::path::PathBuf>, reason: ReadReason) -> Self {
        Self {
            host: host.into(),
            jail: None,
            kind: ReadKind::Metadata,
            exec: false,
            reason,
        }
    }

    /// A read grant matching an absolute-path regex (e.g. PTY slaves).
    pub fn regex(pattern: impl Into<String>, reason: ReadReason) -> Self {
        let pattern = pattern.into();
        Self {
            host: std::path::PathBuf::from("/"),
            jail: None,
            kind: ReadKind::Regex(pattern),
            exec: false,
            reason,
        }
    }

    /// Mark this grant as also executable.
    pub fn executable(mut self) -> Self {
        self.exec = true;
        self
    }

    /// Remap the grant to a different path inside the jail (Linux bind only).
    pub fn at_jail_path(mut self, jail: impl Into<std::path::PathBuf>) -> Self {
        self.jail = Some(jail.into());
        self
    }
}

/// The always-needed OS read set for a CLI under the jail.
///
/// Deliberately absent: `/private/var/folders`, the host's per-user temp and cache base. It is
/// shared by every session on the machine and by every other application the user runs, so a jail
/// holding it holds far more than the tree its plan declares. A confined process has its `HOME` and
/// `TMPDIR` pointed inside the plan's own scratch dir (`scratch_runner_env` in the implementation),
/// and the jails this baseline serves — the workspace tool runner, the confined shell, and `claude`
/// itself — all start and work without it.
#[cfg(target_os = "macos")]
pub fn system_baseline_reads() -> Vec<ReadSpec> {
    let exec_subpath = |p: &str| ReadSpec::subpath(p, ReadReason::SystemLibs).executable();
    let subpath = |p: &str| ReadSpec::subpath(p, ReadReason::SystemLibs);
    let cache = |p: &str| ReadSpec::subpath(p, ReadReason::OsCaches);
    vec![
        ReadSpec::literal("/", ReadReason::DyldRoot),
        subpath("/usr/lib"),
        exec_subpath("/usr/libexec"),
        subpath("/System"),
        subpath("/Library"),
        subpath("/private/var/db/dyld"),
        subpath("/private/etc"),
        exec_subpath("/usr/bin"),
        exec_subpath("/bin"),
        exec_subpath("/sbin"),
        cache("/usr/share/zoneinfo"),
        cache("/private/var/db/timezone"),
        subpath("/private/var/select"),
        subpath("/usr/share/icu"),
        ReadSpec::literal("/dev/null", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/zero", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/random", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/urandom", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/dtracehelper", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/stdin", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/stdout", ReadReason::SystemLibs),
        ReadSpec::literal("/dev/stderr", ReadReason::SystemLibs),
        ReadSpec::regex("^/dev/fd/[0-9]+$", ReadReason::Pty),
        ReadSpec::literal("/dev/ptmx", ReadReason::Pty),
        ReadSpec::regex("^/dev/tty.*", ReadReason::Pty),
        ReadSpec::regex("^/dev/ttys[0-9]+$", ReadReason::Pty),
    ]
}

/// The library directories are executable, not only readable: the cgroups backend mounts a read that
/// is not executable `noexec`, and Linux then refuses to start a program whose dynamic loader is on
/// that mount, or to map a library from it.
#[cfg(not(target_os = "macos"))]
pub fn system_baseline_reads() -> Vec<ReadSpec> {
    let exec_subpath = |p: &str| ReadSpec::subpath(p, ReadReason::SystemLibs).executable();
    let subpath = |p: &str| ReadSpec::subpath(p, ReadReason::SystemLibs);
    [
        exec_subpath("/usr/bin"),
        exec_subpath("/bin"),
        exec_subpath("/usr/lib"),
        exec_subpath("/lib"),
        exec_subpath("/lib64"),
        exec_subpath("/usr/lib64"),
        subpath("/etc/ssl/certs"),
        ReadSpec::literal("/etc/resolv.conf", ReadReason::SystemLibs),
        ReadSpec::literal("/etc/ld.so.cache", ReadReason::SystemLibs),
        subpath("/usr/share/zoneinfo"),
    ]
    .into_iter()
    .filter(|r| std::path::Path::new(&r.host).exists())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn the_library_directories_are_granted_executable_for_the_dynamic_loader() {
        // When
        let reads = system_baseline_reads();

        // Then
        let library_dirs: Vec<(&std::path::Path, bool)> = reads
            .iter()
            .filter(|r| r.host.to_string_lossy().contains("/lib"))
            .map(|r| (r.host.as_path(), r.exec))
            .collect();
        assert!(
            !library_dirs.is_empty() && library_dirs.iter().all(|(_, exec)| *exec),
            "every library directory must be executable: {library_dirs:?}"
        );
    }
}
