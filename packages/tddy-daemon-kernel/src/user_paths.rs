//! Where a user's things live under the tddy data root: the sessions base, the projects directory
//! and the repos base, resolved per OS user.
//!
//! Lifted by `#unbundle` node 1 out of `user_sessions_path.rs` and `tddy_user_config.rs` — the four
//! path resolvers and the one settings read that families E, F, G and H reach, and nothing else.
//! `username_for_uid` (the SO_PEERCRED peer-trust path) stayed behind, now in
//! `tddy-session-lifecycle/src/user_sessions_path.rs`; `project_path_under_home_from_user_relative`
//! (project cloning) moved with the Project family to
//! `tddy-daemon-rpc/src/project/clone_destination.rs`. No moving module names either.
//!
//! `#flat-ports` p10 moved the passwd lookup ([`home_dir_for_user`]) and the per-user settings read
//! ([`TddyUserHomeConfig`], [`load_tddy_user_config_on`], [`spawn_path_extra_for_home`]) into the
//! `tddy-daemon-kernel-privilege` library, beside the other passwd lookups; they are re-exported
//! here, so every path below keeps resolving.

use std::path::{Path, PathBuf};

use tddy_daemon_kernel_privilege::home_dir_for_user;

pub use tddy_daemon_kernel_privilege::{
    load_tddy_user_config_on, spawn_path_extra_for_home, TddyUserHomeConfig,
};

/// The real [`UserDirs`]: the path layout above, as the daemon that owns its configuration
/// resolves it. The wiring crate builds one and hands it to every surface that holds the port.
pub struct OsUserDirs;

impl crate::api::UserDirs for OsUserDirs {
    fn sessions_base_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
        sessions_base_for_user(os_user, config_dir)
    }

    fn projects_path_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
        projects_path_for_user(os_user, config_dir)
    }

    fn repos_base_for_user(&self, os_user: &str, repos_base_path: &str) -> Option<PathBuf> {
        repos_base_for_user(os_user, repos_base_path)
    }
}

/// Resolve the sessions base path for an OS user.
///
/// If `config_dir` is `Some`, it is used directly (config is the single source of truth).
/// Otherwise falls back to the profile default (`tmp/.tddy` in debug, `$HOME/.tddy` in release).
///
/// Callers (e.g. `list_sessions_in_dir`) append `SESSIONS_SUBDIR` ("sessions") to reach
/// the actual session directories at `~/.tddy/sessions/{session_id}/`.
#[cfg(unix)]
pub fn sessions_base_for_user(os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(d) = config_dir {
        return Some(d.to_path_buf());
    }
    tddy_core::output::default_tddy_data_dir()
        .or_else(|| home_dir_for_user(os_user).map(|h| h.join(".tddy")))
}

#[cfg(not(unix))]
pub fn sessions_base_for_user(_os_user: &str, _config_dir: Option<&Path>) -> Option<PathBuf> {
    None
}

/// Directory containing `projects.yaml` (`{tddy_data_dir}/projects/`).
///
/// When `config_dir` is `Some`, it is used as the data root.
/// Otherwise falls back to the profile default or `$HOME/.tddy`.
#[cfg(unix)]
pub fn projects_path_for_user(os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
    let base = sessions_base_for_user(os_user, config_dir)?;
    Some(base.join("projects"))
}

#[cfg(not(unix))]
pub fn projects_path_for_user(_os_user: &str, _config_dir: Option<&Path>) -> Option<PathBuf> {
    None
}

/// Base directory for cloned repos (~user/{repos_base_path}/).
#[cfg(unix)]
pub fn repos_base_for_user(os_user: &str, repos_base_path: &str) -> Option<PathBuf> {
    Some(home_dir_for_user(os_user)?.join(repos_base_path))
}

#[cfg(not(unix))]
pub fn repos_base_for_user(_os_user: &str, _repos_base_path: &str) -> Option<PathBuf> {
    None
}
