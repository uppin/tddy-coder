//! The git every test runs (`#bazel-rust-2` 8/19): the stub, never the host's `git`.
//!
//! [`program`] is `TDDY_GIT_BIN` when set (`./test`, CI and Bazel set it), else `tddy-git-stub` in the
//! workspace bin dir of the running test's profile. A missing stub panics naming
//! `cargo build -p tddy-git-stub`; there is no fall back to `git` on `PATH`.
//!
//! [`host_git_until`] is the transitional marker for a test whose git use the stub does not cover
//! yet: it points `TDDY_GIT_BIN` at the host `git` for that test and names the stub node that moves
//! it. The last stub node deletes it.

use std::path::PathBuf;
use std::process::Command;

pub use tddy_git_exec::GIT_BIN_ENV;

/// The workspace binary name of the stub.
pub const STUB_BIN: &str = "tddy-git-stub";

/// The git program tests run: `TDDY_GIT_BIN`, else the built stub.
pub fn program() -> PathBuf {
    // TODO(git-stub-local): implement
    todo!("git_stub::program")
}

/// A `std::process::Command` on [`program`].
pub fn command() -> Command {
    // TODO(git-stub-local): implement
    todo!("git_stub::command")
}

/// Restores `TDDY_GIT_BIN` to what it was when dropped.
#[must_use = "the host git is used only while the guard lives"]
pub struct HostGitGuard {
    previous: Option<std::ffi::OsString>,
    node: &'static str,
}

impl HostGitGuard {
    /// The stub node that moves this test onto the stub.
    pub fn node(&self) -> &'static str {
        self.node
    }
}

impl Drop for HostGitGuard {
    fn drop(&mut self) {
        // TODO(git-stub-local): implement — restore `previous`
        let _ = &self.previous;
    }
}

/// Run the rest of this test against the host `git` until stub node `node` lands.
pub fn host_git_until(node: &'static str) -> HostGitGuard {
    // TODO(git-stub-local): implement
    let _ = node;
    todo!("git_stub::host_git_until")
}
