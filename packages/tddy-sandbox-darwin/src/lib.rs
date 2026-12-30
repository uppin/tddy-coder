//! macOS Seatbelt (`sandbox-exec`) sandbox implementation.

mod profile;
mod spawn;

pub use profile::render_plan;
pub use spawn::{sandbox_exec_argv, spawn_plan};
