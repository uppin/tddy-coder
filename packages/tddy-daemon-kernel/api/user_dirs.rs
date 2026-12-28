//! Where a user's things live under the tddy data root — the path layout a daemon-side surface
//! reads without reaching into the kernel's user-path implementation.
//!
//! A port of `#flat-ports` p10: the kernel's `user_paths` module resolves these for the daemon
//! that owns its configuration (`OsUserDirs`, built by the wiring crate); a subsystem that needs
//! a user's sessions base, projects directory or repos base holds this trait instead of the
//! kernel. The passwd lookup underneath lives in `tddy-daemon-kernel-privilege`
//! (`home_dir_for_user`), beside the other account lookups.

use std::path::PathBuf;

/// The per-user tddy-data-root path layout: where a user's sessions, projects and cloned repos
/// live.
pub trait UserDirs: Send + Sync {
    /// Resolve the sessions base path for an OS user: `config_dir` when one is given (config is
    /// the single source of truth), else the profile default, else the user's home `~/.tddy`.
    /// Callers append `SESSIONS_SUBDIR` to reach the session directories.
    fn sessions_base_for_user(
        &self,
        os_user: &str,
        config_dir: Option<&std::path::Path>,
    ) -> Option<PathBuf>;

    /// Directory containing `projects.yaml` (`{tddy_data_dir}/projects/`).
    fn projects_path_for_user(
        &self,
        os_user: &str,
        config_dir: Option<&std::path::Path>,
    ) -> Option<PathBuf>;

    /// Base directory for cloned repos (`~user/{repos_base_path}/`).
    fn repos_base_for_user(&self, os_user: &str, repos_base_path: &str) -> Option<PathBuf>;
}
