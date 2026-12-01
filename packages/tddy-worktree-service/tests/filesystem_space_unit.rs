//! Reading `df -Pk` output into the free space of the filesystem holding a worktree.
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-worktree-free-disk-space.md.

use pretty_assertions::assert_eq;
use tddy_worktree_service::filesystem_space::{parse_df_portable, FilesystemSpace};

const KIB: u64 = 1024;

#[test]
fn a_linux_df_line_gives_free_and_total_bytes() {
    // Given what GNU df prints on a Coder workspace
    let stdout = "Filesystem     1024-blocks     Used Available Capacity Mounted on\n\
                  /dev/sda1        102400000 61440000  40960000      60% /home/coder\n";

    // When / Then
    assert_eq!(
        parse_df_portable(stdout),
        Some(FilesystemSpace {
            free_bytes: 40_960_000 * KIB,
            total_bytes: 102_400_000 * KIB
        })
    );
}

#[test]
fn a_macos_df_line_gives_free_and_total_bytes() {
    // Given what BSD df -Pk prints on the daemon's Mac
    let stdout = "Filesystem     1024-blocks      Used Available Capacity  Mounted on\n\
                  /dev/disk3s5     971350180 779092164  99614432    89%    /System/Volumes/Data\n";

    // When / Then
    assert_eq!(
        parse_df_portable(stdout),
        Some(FilesystemSpace {
            free_bytes: 99_614_432 * KIB,
            total_bytes: 971_350_180 * KIB
        })
    );
}

#[test]
fn a_long_device_name_wrapped_onto_its_own_line_is_still_read() {
    // Given a df whose device name pushed the numbers onto the next line
    let stdout = "Filesystem 1024-blocks Used Available Capacity Mounted on\n\
                  coder-workspace-volume-with-a-very-long-name:/export\n\
                  2048 1024 1024 50% /home/coder\n";

    // When / Then
    assert_eq!(
        parse_df_portable(stdout),
        Some(FilesystemSpace {
            free_bytes: 1024 * KIB,
            total_bytes: 2048 * KIB
        })
    );
}

#[test]
fn output_with_no_filesystem_line_is_unknown() {
    assert_eq!(
        parse_df_portable("Filesystem 1024-blocks Used Available Capacity Mounted on\n"),
        None
    );
}

#[test]
fn an_error_message_is_unknown() {
    assert_eq!(
        parse_df_portable("df: /nowhere: No such file or directory\n"),
        None
    );
}
