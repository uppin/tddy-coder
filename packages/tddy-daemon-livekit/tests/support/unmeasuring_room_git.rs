//! The room git of a test whose registry hosts no room: asking it anything fails the test.

use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_git_exec_contract::GitProgram;
use tddy_worktree_service_api::api::host_worktrees::{BoundedGit, RoomGit, WorktreeMeasurement};

struct UnmeasuringRoomGit;

impl WorktreeMeasurement for UnmeasuringRoomGit {
    fn snapshot_worktree_within(
        &self,
        _: &GitProgram,
        root: &Path,
        _: Duration,
    ) -> WorktreeSnapshot {
        panic!("this test hosts no room, yet {root:?} was measured");
    }
}

impl BoundedGit for UnmeasuringRoomGit {
    fn output(
        &self,
        _: &GitProgram,
        root: &Path,
        args: &[&str],
        _: &[(&str, &OsStr)],
        _: Instant,
    ) -> Result<Vec<u8>, String> {
        panic!("this test hosts no room, yet git {args:?} was asked for in {root:?}");
    }

    fn stdout(&self, _: &GitProgram, root: &Path, args: &[&str], _: Instant) -> String {
        panic!("this test hosts no room, yet git {args:?} was asked for in {root:?}");
    }

    fn stdout_with(
        &self,
        _: &GitProgram,
        root: &Path,
        args: &[&str],
        _: &[(&str, &OsStr)],
        _: Instant,
    ) -> String {
        panic!("this test hosts no room, yet git {args:?} was asked for in {root:?}");
    }
}

impl RoomGit for UnmeasuringRoomGit {}

/// A room git that is never asked anything.
pub fn an_unmeasuring_room_git() -> Arc<dyn RoomGit> {
    Arc::new(UnmeasuringRoomGit)
}
