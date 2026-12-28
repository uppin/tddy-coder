//! The git every test runs (`#bazel-rust-2` 8/19): the stub, never the host's `git`.
//!
//! [`program`] is `TDDY_GIT_BIN` when set (`./test`, CI and Bazel set it), else `tddy-git-stub` in the
//! workspace bin dir of the running test's profile. A missing stub panics naming the test run
//! that builds it; there is no fall back to `git` on `PATH`.
//!
//! [`real_git_interop`] lends the host `git` only to the small named real-git interop set
//! ([`REAL_GIT_INTEROP_TESTS`]), guarded call site for call site by `tddy-testing-commons`. Every
//! other test runs the stub.
//!
//! This lives in `tddy-workspace-bins`, which has no dependencies, rather than in
//! `tddy-testing-commons` (which re-exports it): `tddy-testing-commons` depends on `tddy-core`,
//! `tddy-sandbox` and `tddy-task`, so a test of any of those crates could not take it as a
//! dev-dependency under Bazel (a dependency cycle). Every crate whose tests run a workspace binary
//! already takes this crate.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

use tddy_git_exec_contract::GitProgram;

use crate::{absolute_program, workspace_bin};

/// The variable that names the git executable (`tddy_git_exec::GIT_BIN_ENV`, which has a test pinning
/// the two to the same string).
pub const GIT_BIN_ENV: &str = "TDDY_GIT_BIN";

/// The workspace binary name of the stub.
pub const STUB_BIN: &str = "tddy-git-stub";

/// The git program tests run: `TDDY_GIT_BIN` (made absolute: Bazel names it relative to the runfiles
/// root), else the built stub.
pub fn program() -> PathBuf {
    match std::env::var(GIT_BIN_ENV) {
        Ok(value) if !value.is_empty() => PathBuf::from(absolute_program(&value)),
        _ => the_built_stub(),
    }
}

fn the_built_stub() -> PathBuf {
    let stub = workspace_bin(STUB_BIN);
    if stub.is_file() {
        return stub;
    }
    panic!(
        "{} is not built — run the test with ./test, which builds the stub git and exports \
         {GIT_BIN_ENV}; `git` on PATH is never used",
        stub.display()
    );
}

/// [`program`] as the value a crate that spawns git takes from its caller.
pub fn git_program() -> GitProgram {
    GitProgram::new(program())
}

/// A `std::process::Command` on [`program`].
pub fn command() -> Command {
    Command::new(program())
}

/// One marked test at a time: the variable is process-wide, so two guards alive together would
/// restore each other's lent value instead of the stub.
static MARKER: Mutex<()> = Mutex::new(());

/// Restores `TDDY_GIT_BIN` to what it was when dropped.
#[must_use = "the host git is used only while the guard lives"]
pub struct HostGitGuard {
    previous: Option<OsString>,
    node: &'static str,
    // Dropped after `Drop::drop` has restored the variable.
    _one_at_a_time: MutexGuard<'static, ()>,
}

impl HostGitGuard {
    /// The stub node that moves this test onto the stub.
    pub fn node(&self) -> &'static str {
        self.node
    }
}

impl Drop for HostGitGuard {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => std::env::set_var(GIT_BIN_ENV, value),
            None => std::env::remove_var(GIT_BIN_ENV),
        }
    }
}

/// The real-git interop set: the only tests that run the host `git`, by test function name.
///
/// Each proves something a stub cannot — that a real git client and a real git server negotiate the
/// pack protocol through our relay, shim or ssh environment — so moving it onto the stub would
/// delete its subject. Every other test reaches git through a port or the stub. The set is
/// non-hermetic (it needs the host `git`, and `sshd` or LiveKit besides), lives only in files named
/// `real_git_interop.rs`, and `tddy-testing-commons`' marker guard holds it to this list, call site
/// for call site.
pub const REAL_GIT_INTEROP_TESTS: &[&str] = &[
    // tddy-worktree-service: a real git client through tddy-remote-git-repo, LiveKit and the
    // daemon's RemoteGitService to a real upload-pack / receive-pack.
    "clones_binary_content_without_corrupting_a_single_byte",
    "passes_gits_own_integrity_check_on_the_cloned_object_database",
    "fetches_a_commit_that_landed_upstream_after_the_clone",
    "pushes_a_new_branch_into_the_daemon_side_repository",
    // …and its opt-in throughput probe (`#[ignore]`), the same transfer at tens of megabytes.
    "clones_a_large_repository_with_every_byte_intact",
    // tddy-git-stub: a real git reading the index the stub wrote — the reader that trusts stat,
    // which the stub's own in-process reading (it hashes content) cannot stand in for.
    "real_git_still_sees_a_file_whose_content_changed_after_an_index_save_kept_its_entry",
    // tddy-agent-launch: a real git over our ssh environment against a user-mode sshd.
    "an_agents_git_over_ssh_with_a_locked_key_waits_for_the_owner_then_completes",
    "a_protected_key_missing_from_the_agent_is_asked_for_once_loaded_and_cloned_in_batch_mode",
];

/// Run the rest of this real-git interop test against the host `git`.
///
/// `test` is the calling test function's name and must be one of [`REAL_GIT_INTEROP_TESTS`]; any
/// other name panics, so the set cannot grow by a call site alone. The host git is the first
/// executable file named `git` on `PATH`; a host without one panics.
pub fn real_git_interop(test: &'static str) -> HostGitGuard {
    if !REAL_GIT_INTEROP_TESTS.contains(&test) {
        panic!(
            "real_git_interop({test:?}): not in the real-git interop set {REAL_GIT_INTEROP_TESTS:?} \
             — reach git through a port or the stub instead"
        );
    }
    lend_the_host_git(test)
}

fn lend_the_host_git(node: &'static str) -> HostGitGuard {
    let host = the_host_git()
        .unwrap_or_else(|| panic!("{node:?}: no `git` executable on PATH to lend this test"));
    let lock = MARKER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(GIT_BIN_ENV);
    std::env::set_var(GIT_BIN_ENV, host);
    HostGitGuard {
        previous,
        node,
        _one_at_a_time: lock,
    }
}

/// Run the rest of this test with `TDDY_GIT_BIN` unset, so a `git` a test puts on a child's `PATH`
/// is the one that runs.
///
/// For a test that supplies its own fake `git` — not a test that needs a real one (that is
/// [`real_git_interop`]) and not one that should run the stub. It is a deliberate, named exception,
/// held under the same one-at-a-time lock so it cannot race an interop test.
pub fn path_git_for_this_test() -> HostGitGuard {
    let lock = MARKER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::var_os(GIT_BIN_ENV);
    std::env::remove_var(GIT_BIN_ENV);
    HostGitGuard {
        previous,
        node: "path-git",
        _one_at_a_time: lock,
    }
}

fn the_host_git() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| is_executable(candidate))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}
