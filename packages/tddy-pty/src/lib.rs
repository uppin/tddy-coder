//! Transport- and host-agnostic PTY core shared by `tddy-daemon` and `tddy-coder`.
//!
//! Provides the PTY spawn spec, the I/O pump that plumbs a `portable_pty` master through a
//! a body on the [`Tasks`](tddy_task_api::api::Tasks) port, and the master registry used for resize/SIGWINCH. Host-specific concerns —
//! OS-user impersonation, privilege drops, per-user `PATH`/`HOME` — live in the daemon, which
//! pre-computes the final `argv`/`env` and passes them in via [`PtySpawnSpec`]. This crate has no
//! notion of an `os_user`.

#[cfg(unix)]
pub mod adopted;
pub mod exit_status;
pub mod registry;
pub mod resize;
pub mod runtime;
pub mod terminal_variables;
pub mod terminal_writer;

#[cfg(unix)]
pub use adopted::{AdoptedPtyMaster, AdoptedPtySpec};
pub use bytes::{self, Bytes};
pub use exit_status::ExitCodeInOutput;
pub use registry::{PtyControl, PtyRegistry};
pub use resize::strip_resize;
pub use runtime::{
    PtyEnvBase, PtyExitHook, PtyReady, PtyRuntime, PtySpawnSpec, DEFAULT_TERM_COLS,
    DEFAULT_TERM_ROWS,
};
pub use terminal_writer::terminal_writer;
