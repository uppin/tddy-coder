//! Processes as values, and the port that reads them from the operating system.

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

/// The processes descending from a set of roots, the roots included, each once.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessTree {
    processes: Vec<ProcessReading>,
}

impl ProcessTree {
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
        self.processes.iter().map(|p| p.resident_bytes).sum()
    }

    /// Σ footprint.
    #[must_use]
    pub fn footprint_bytes(&self) -> u64 {
        self.processes.iter().map(|p| p.footprint_bytes).sum()
    }

    /// Σ (`cpu_seconds` + `reaped_children_cpu_seconds`).
    #[must_use]
    pub fn cpu_seconds(&self) -> f64 {
        self.processes
            .iter()
            .map(|p| p.cpu_seconds + p.reaped_children_cpu_seconds)
            .sum()
    }

    /// The `n` largest by footprint, largest first; equal footprints by ascending pid.
    #[must_use]
    pub fn largest_by_footprint(&self, n: usize) -> Vec<&ProcessReading> {
        let mut largest: Vec<&ProcessReading> = self.processes.iter().collect();
        largest.sort_by(|a, b| {
            b.footprint_bytes
                .cmp(&a.footprint_bytes)
                .then_with(|| a.pid.cmp(&b.pid))
        });
        largest.truncate(n);
        largest
    }
}

/// One reading of this process.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ProcessSnapshot {
    pub resident_bytes: u64,
    pub open_fds: u64,
    pub threads: u64,
    /// User + system CPU time since the process started.
    pub cpu_seconds: f64,
}

/// Reads processes from the operating system.
pub trait ProcessReader: Send + Sync {
    /// The tree of the descendants of `roots` now, the roots included. `NotFound` when a root has no
    /// process; `PermissionDenied` when any process of the tree cannot be read. A descendant that
    /// exits between being listed and being read is not in the tree.
    fn walk(&self, roots: &[u32]) -> io::Result<ProcessTree>;

    /// This process, now.
    fn snapshot(&self) -> io::Result<ProcessSnapshot>;
}
