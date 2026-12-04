//! This process's resident memory, open descriptors, threads and CPU time — on Linux from `/proc`,
//! on macOS from `proc_pidinfo` and `/dev/fd`. (`/proc/self/fd` does not exist on macOS, which is
//! where Tddy Desktop runs, so the old descriptor count read 0 there.)

/// One reading of this process.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProcessSnapshot {
    pub resident_bytes: u64,
    pub open_fds: u64,
    pub threads: u64,
    /// User + system CPU time since the process started.
    pub cpu_seconds: f64,
}

/// Reads [`ProcessSnapshot`]s of the current process.
pub struct ProcessStats;

impl ProcessStats {
    /// This process, now.
    pub fn sample() -> std::io::Result<ProcessSnapshot> {
        // TODO(metrics-store): implement — Linux `/proc/self/{statm,status,stat,fd}`; macOS
        // `libc::proc_pidinfo(PROC_PIDTASKINFO)` + `/dev/fd`.
        Ok(ProcessSnapshot::default())
    }
}
