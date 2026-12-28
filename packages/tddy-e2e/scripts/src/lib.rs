//! Contract checks of the repository's shell scripts, shared by the suites in `tests/`.
//!
//! The scripts are data. No crate of this repository is linked, so a change in one rebuilds nothing here.

pub mod dev_script_contract;
pub mod install_contract;
pub mod web_dev_contract;

/// This process's `PATH` without its relative entries — the value to hand a script run from a
/// checkout copy. Bazel's test runner puts `.` first on `PATH` (`test-setup.sh`), so from a
/// directory holding the repo's `install` a bare `install -m …` resolved to the script itself
/// instead of coreutils' `install`. Under cargo `PATH` holds no relative entry: the same value.
pub fn path_without_relative_entries() -> std::ffi::OsString {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(std::env::split_paths(&path).filter(|entry| entry.is_absolute()))
        .expect("PATH entries rejoin")
}
