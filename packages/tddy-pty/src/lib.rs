//! Transport- and host-agnostic PTY core shared by `tddy-daemon` and `tddy-coder`.
//!
//! Provides the PTY spawn spec, the I/O pump that plumbs a `portable_pty` master through a
//! a body on the [`Tasks`](tddy_task_api::api::Tasks) port, and the master registry used for resize/SIGWINCH. Host-specific concerns —
//! OS-user impersonation, privilege drops, per-user `PATH`/`HOME` — live in the daemon, which
//! pre-computes the final `argv`/`env` and passes them in via [`PtySpawnSpec`]. This crate has no
//! notion of an `os_user`.

#[cfg(unix)]
pub mod adopted;
pub use tddy_pty_contract::adopted_spec;
pub mod exit_status;
pub mod registry;
pub mod runtime;
pub mod spawner;
mod terminal_variables;

pub use tddy_pty_api::api;
pub use tddy_pty_terminal::{resize, strip_resize, terminal_writer};

pub use crate::adopted_spec::AdoptedPtySpec;
#[cfg(unix)]
pub use adopted::AdoptedPtyMaster;
pub use api::{
    ExitCodeInOutput, PtyControl, PtyEnvBase, PtyExitHook, PtyReady, PtyRegistry, PtySpawnSpec,
    PtySpawner, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS,
};
pub use bytes::{self, Bytes};
pub use runtime::PtyRuntime;
pub use spawner::NativePtySpawner;
