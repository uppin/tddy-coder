//! The free space of the filesystem holding a worktree, measured where the worktree lives.
//!
//! The values and the parser of `df -Pk` are in the interface
//! ([`crate::api::filesystem_space`]); running `df` on this host is here.
//! Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md.

pub use crate::api::filesystem_space::{
    df_command, free_space_is_low, parse_df_portable, FilesystemSpace, FilesystemSpaceProbe,
    LOW_FREE_SPACE_BYTES,
};

/// The filesystem holding `path` on this host, measured the same way a target's is: `df -Pk <path>`,
/// read by [`parse_df_portable`]. `None` when the measurement fails or answers nothing readable —
/// the caller reports "unknown", never another filesystem's numbers.
pub fn local_filesystem_space(path: &std::path::Path) -> Option<FilesystemSpace> {
    let output = std::process::Command::new("df")
        .arg("-Pk")
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_df_portable(&String::from_utf8_lossy(&output.stdout))
}

/// The production [`FilesystemSpaceProbe`]: [`local_filesystem_space`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DfFilesystemSpaceProbe;

impl FilesystemSpaceProbe for DfFilesystemSpaceProbe {
    fn local_filesystem_space(&self, path: &std::path::Path) -> Option<FilesystemSpace> {
        local_filesystem_space(path)
    }
}
