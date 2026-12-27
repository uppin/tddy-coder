//! tddy-host-roster — a session's hosts roster: automatic and manual entries, their live state
//! (reachability, lifecycle, running lifecycle task, free disk) and the poller that keeps it fresh.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md

use std::time::Duration;

pub mod activity;
pub mod disk;
pub mod examples;
pub mod install;
pub mod launch_script_store;
pub mod model;
pub mod poller;
pub mod port_adapter;
pub mod ports;
mod probe;
pub mod roster;
pub mod session_owners;
pub mod session_source;
pub mod shim;
pub mod store;

pub use disk::{peer_disk_failure, RemoteShellDiskProbe};
pub use examples::example_launch_script;
pub use install::{
    install_launch_scripts, probe_launch_scripts, LaunchInstallOutcome, LAUNCH_BIN_DIR,
    START_SCRIPT_NAME,
};
pub use launch_script_store::{LaunchScriptRecord, LaunchScriptStore, LAUNCH_SCRIPTS_FILE};
pub use model::{
    launch_script_sha256, repo_key_for, AutoHost, DiskReading, HostDescription, HostDisk,
    HostLaunchScript, HostLaunchScriptSet, ManualHost, Reachability, RosterEntry, RosterError,
    RosterHostKind, RosterHostView, RosterOrigin, RosterRecord, RosterUpdate, RunningTaskRef,
    WorktreeLaunchScriptSet,
};
pub use poller::RosterPoller;
pub use port_adapter::{roster_host_of, RosterPort};
pub use ports::{
    DaemonDiskSource, DiskProbe, DiskProbeFailure, HostDirectory, RosterClock, RosterSessionSource,
    ShellForHost,
};
pub use roster::{HostRoster, HostRosterDeps, SessionsBaseOf};
pub use session_owners::{ConfiguredSessionOwners, OsUsersOf};
pub use session_source::SessionDirRosterSource;
pub use shim::{shim_dir_in_worktree, tddy_tools_shim, TDDY_TOOLS_SHIM_NAME};
pub use store::{HostRosterStore, ROSTER_FILE};

/// How often a watched host's state is read.
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);

/// How often while one of its lifecycle tasks runs.
pub const ACTIVE_TASK_POLL_INTERVAL: Duration = Duration::from_secs(5);

/// How often a running host's disk is measured.
pub const DISK_PROBE_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// How long one probe (a state read, a remote `df`) may take before the host reads unreachable.
pub const PROBE_DEADLINE: Duration = Duration::from_secs(15);

/// Whether `path` is a directory on `fs`, following a final symlink.
pub(crate) fn is_dir(fs: &dyn tddy_fs_contract::Fs, path: &std::path::Path) -> bool {
    fs.metadata_follow(path)
        .is_ok_and(|metadata| metadata.kind == tddy_fs_contract::FsKind::Dir)
}
