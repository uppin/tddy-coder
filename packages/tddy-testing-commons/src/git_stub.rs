//! The git every test runs (`#bazel-rust-2` 8/19): the stub, never the host's `git`. The
//! implementation is `tddy_workspace_bins::git_stub` (a dependency-free leaf, so a crate that
//! `tddy-testing-commons` depends on can use it too); this module is the name tests in crates that do
//! take `tddy-testing-commons` import it by.

pub use tddy_git_exec::GIT_BIN_ENV;
pub use tddy_workspace_bins::git_stub::{
    command, host_git_until, path_git_for_this_test, program, real_git_interop, HostGitGuard,
    REAL_GIT_INTEROP_TESTS, STUB_BIN,
};
