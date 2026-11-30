//! The free space of the filesystem holding a worktree, measured where the worktree lives.
//!
//! One measurement for every place a worktree can be: the daemon's own disk and an SSH/Coder
//! target alike run `df -Pk <worktree>` (POSIX output, 1024-byte blocks), so the parser is the only
//! thing that interprets the numbers and a local row and a target row can never disagree on units.
//! Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md.

/// Free and total bytes of one filesystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilesystemSpace {
    pub free_bytes: u64,
    pub total_bytes: u64,
}

/// The `df -Pk <path>` command line for `quoted_path` (already shell-quoted).
#[must_use]
pub fn df_command(quoted_path: &str) -> String {
    format!("df -Pk {quoted_path}")
}

/// Parse the stdout of [`df_command`]: the last line's 2nd (total) and 4th (available) columns,
/// in KiB. `None` when the output holds no such line — the caller reports "unknown", never zero
/// free space and never another filesystem's numbers.
#[must_use]
pub fn parse_df_portable(stdout: &str) -> Option<FilesystemSpace> {
    let _ = stdout;
    todo!("parse POSIX df output")
}
