//! What the writer of a launch script and the reader of one both compute from text: where the
//! scripts live on a target, the keys and hashes they are cached under, the `tddy-tools` shim
//! installed beside them and the example scripts tddy ships. A library part of
//! `tddy-host-roster`: pure functions and constants, no state.

pub mod examples;
pub mod shim;
pub mod targets;

pub use examples::{CODER_EXAMPLE, SSH_EXAMPLE};
pub use shim::{shim_dir_in_worktree, tddy_tools_shim, TDDY_TOOLS_SHIM_NAME};
pub use targets::{launch_script_sha256, repo_key_for, LAUNCH_BIN_DIR, START_SCRIPT_NAME};
