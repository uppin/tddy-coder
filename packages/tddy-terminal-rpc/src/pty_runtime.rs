//! The daemon's OS-user impersonation vocabulary and the PTY sizes and ready signal, at the paths
//! callers have always used. The PTY spawn itself is `tddy-pty`'s, and the wrapper that applies an
//! `os_user` to it is `tddy-cli-sessions`' `pty_runtime`.

/// Becoming another OS user, derived in [`tddy_daemon_kernel::privilege_drop`].
///
/// These five are the only symbols of this module a subsystem crate reaches, and both crates that
/// reach them — `tddy-host-service`'s `ssh_agent` and `tddy-worktree-service`'s
/// `remote_git_service` — have left this one. Re-exported so every caller here keeps its
/// `crate::pty_runtime::…` path.
pub use tddy_daemon_kernel_privilege::{
    pty_requires_privilege_drop, pty_user_env_overrides, resolve_pty_os_user,
    wrap_argv_for_privilege_drop, ResolvedPtyUser,
};

// The terminal sizes and the ready signal, from the PTY interface. The os-user spawn wrapper that
// used to live here is `tddy-cli-sessions`' `pty_runtime`, its only caller.
pub use tddy_pty_api::api::{PtyReady, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS};
