//! This process's **tddy toolchain**: the reads that feed
//! [`TddyToolchain::resolve_from`](tddy_daemon_kernel_config::toolchain::TddyToolchain::resolve_from).
//!
//! The value and the rule live in `tddy-daemon-kernel-config`, which reads nothing from the process.
//! `TDDY_TOOLCHAIN_DIR`, the running executable and the current directory are read here, and only
//! here; a crate that may not depend on this one is handed the resolved value.

use std::path::PathBuf;

use tddy_daemon_kernel_config::toolchain::TddyToolchain;
use tddy_daemon_kernel_config::DaemonConfig;

/// Environment variable naming the toolchain directory explicitly (highest priority).
pub const TOOLCHAIN_DIR_ENV: &str = "TDDY_TOOLCHAIN_DIR";

/// Resolve from this process: `TDDY_TOOLCHAIN_DIR`, then `configured_dir`, then the directory
/// holding the running executable (`target/debug/deps` folded up to `target/debug`, so a test
/// binary finds the same set a daemon does).
#[must_use]
pub fn toolchain_of_this_process(configured_dir: Option<&str>) -> TddyToolchain {
    let env_dir = std::env::var(TOOLCHAIN_DIR_ENV).ok();
    let exe_dir = std::env::current_exe().ok().and_then(|exe| {
        let mut dir = exe.parent()?.to_path_buf();
        if dir.file_name().and_then(|n| n.to_str()) == Some("deps") {
            dir.pop();
        }
        Some(dir)
    });
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    TddyToolchain::resolve_from(env_dir.as_deref(), configured_dir, exe_dir.as_deref(), &cwd)
}

/// This deployment's tddy toolchain — where its binaries are, resolved absolutely.
///
/// Never derived from `allowed_tools`: that list is the operator's menu of `tddy-coder`
/// builds, not a statement about where the toolchain lives.
#[must_use]
pub fn toolchain(config: &DaemonConfig) -> TddyToolchain {
    toolchain_of_this_process(config.toolchain_dir.as_deref())
}
