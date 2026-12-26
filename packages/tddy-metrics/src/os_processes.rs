//! The operating system behind the [`ProcessReader`] port.

use std::io;

use crate::api::{ProcessReader, ProcessSnapshot, ProcessTree};

/// Reads this host's processes: `/proc` on Linux, `libproc` on macOS.
#[derive(Debug, Clone, Copy, Default)]
pub struct OsProcesses;

impl ProcessReader for OsProcesses {
    fn walk(&self, roots: &[u32]) -> io::Result<ProcessTree> {
        crate::process_tree::walk(roots)
    }

    fn snapshot(&self) -> io::Result<ProcessSnapshot> {
        crate::process_stats::ProcessStats::sample()
    }
}
