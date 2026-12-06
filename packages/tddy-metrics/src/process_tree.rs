//! Any process, and the processes descending from a set of roots — on Linux from `/proc`, on macOS
//! from `libproc` (`proc_pid_rusage`, `proc_pidinfo`, `proc_listchildpids`).
//!
//! Memory is read two ways. `resident_bytes` is the resident set. `footprint_bytes` is what the
//! process has dirtied whether it is resident, compressed or swapped out: on macOS
//! `ri_phys_footprint` (Activity Monitor's Memory column), on Linux `RssAnon` + `VmSwap`. RSS alone
//! under-reports a process the compressor or swap holds — the 2026-12-06 frozen-agent post-mortem.

use std::io;

/// One process, read once.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessReading {
    pub pid: u32,
    pub ppid: u32,
    /// The kernel's short name: `/proc/<pid>/comm` on Linux, `pbi_comm` on macOS.
    pub command: String,
    pub resident_bytes: u64,
    /// macOS `ri_phys_footprint`; Linux `RssAnon` + `VmSwap`.
    pub footprint_bytes: u64,
    /// User + system time of this process.
    pub cpu_seconds: f64,
    /// User + system time of the children this process has waited for.
    pub reaped_children_cpu_seconds: f64,
}

/// `pid`, now. `NotFound` when no process has it; `PermissionDenied` when this process may not
/// inspect it.
pub fn read_process(pid: u32) -> io::Result<ProcessReading> {
    // TODO(session-process-metrics): implement — Linux /proc/<pid>/{stat,status,comm}; macOS
    // proc_pid_rusage(RUSAGE_INFO_V4) + proc_pidinfo(PROC_PIDTBSDINFO); ESRCH → NotFound,
    // EPERM/EACCES → PermissionDenied.
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("reading process {pid} is not implemented"),
    ))
}

/// The processes descending from a set of roots, the roots included, each once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessTree {
    processes: Vec<ProcessReading>,
}

impl ProcessTree {
    /// Walk the descendants of `roots` now. `NotFound` when a root has no process;
    /// `PermissionDenied` when any process of the tree cannot be read. A descendant that exits
    /// between being listed and being read is not in the tree.
    pub fn walk(roots: &[u32]) -> io::Result<ProcessTree> {
        // TODO(session-process-metrics): implement — macOS proc_listchildpids per level; Linux one
        // /proc scan building the ppid → children map.
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("walking the process tree of {roots:?} is not implemented"),
        ))
    }

    /// A tree of exactly these readings.
    #[must_use]
    pub fn from_readings(readings: Vec<ProcessReading>) -> ProcessTree {
        ProcessTree {
            processes: readings,
        }
    }

    #[must_use]
    pub fn processes(&self) -> &[ProcessReading] {
        &self.processes
    }

    #[must_use]
    pub fn process_count(&self) -> usize {
        self.processes.len()
    }

    /// Σ resident set size.
    #[must_use]
    pub fn resident_bytes(&self) -> u64 {
        // TODO(session-process-metrics): implement
        0
    }

    /// Σ footprint.
    #[must_use]
    pub fn footprint_bytes(&self) -> u64 {
        // TODO(session-process-metrics): implement
        0
    }

    /// Σ (`cpu_seconds` + `reaped_children_cpu_seconds`).
    #[must_use]
    pub fn cpu_seconds(&self) -> f64 {
        // TODO(session-process-metrics): implement
        0.0
    }

    /// The `n` largest by footprint, largest first; equal footprints by ascending pid.
    #[must_use]
    pub fn largest_by_footprint(&self, n: usize) -> Vec<&ProcessReading> {
        // TODO(session-process-metrics): implement
        let _ = n;
        Vec::new()
    }
}
