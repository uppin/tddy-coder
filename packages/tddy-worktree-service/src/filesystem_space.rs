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

/// Free space below this is low: 25 GiB, binary units. The one threshold the UI and the agent
/// tools flag by, so a tool answer and the screen beside it can never disagree.
pub const LOW_FREE_SPACE_BYTES: u64 = 25 * 1024 * 1024 * 1024;

/// Whether `free_bytes` is known and below [`LOW_FREE_SPACE_BYTES`]. Unknown (0) is not low.
#[must_use]
pub fn free_space_is_low(free_bytes: u64) -> bool {
    free_bytes > 0 && free_bytes < LOW_FREE_SPACE_BYTES
}

/// The `df -Pk <path>` command line for `quoted_path` (already shell-quoted).
#[must_use]
pub fn df_command(quoted_path: &str) -> String {
    format!("df -Pk {quoted_path}")
}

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

/// Parse the stdout of [`df_command`]: the last line's 2nd (total) and 4th (available) columns,
/// in KiB. `None` when the output holds no such line — the caller reports "unknown", never zero
/// free space and never another filesystem's numbers.
#[must_use]
pub fn parse_df_portable(stdout: &str) -> Option<FilesystemSpace> {
    stdout.lines().filter_map(parse_df_line).next_back()
}

/// One `df -Pk` data line. POSIX output puts the filesystem on one line —
/// `device total used available capacity% mount` — and, when the device name is longer than the
/// column width, wraps it: the device alone on one line, the numbers on the next. A line that is
/// neither — the header, an error message — parses to `None`.
fn parse_df_line(line: &str) -> Option<FilesystemSpace> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    // Exactly five fields is the numbers-only continuation of a wrapped device line
    // (`total used available capacity% mount`); six or more is the one-line form, where a mount
    // point containing spaces adds fields after the columns — never before them.
    let (total, available, capacity) = match fields.len() {
        0..=4 => return None,
        5 => (fields[0], fields[2], fields[3]),
        _ => (fields[1], fields[3], fields[4]),
    };
    if !capacity.ends_with('%') {
        return None;
    }
    Some(FilesystemSpace {
        free_bytes: available.parse::<u64>().ok()? * KIB,
        total_bytes: total.parse::<u64>().ok()? * KIB,
    })
}

/// KiB per block: `df -Pk` reports its columns in 1024-byte blocks.
const KIB: u64 = 1024;
