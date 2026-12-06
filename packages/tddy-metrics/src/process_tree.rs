//! Any process, and the processes descending from a set of roots — on Linux from `/proc`, on macOS
//! from `libproc` (`proc_pid_rusage`, `proc_pidinfo`, `proc_listchildpids`).
//!
//! Memory is read two ways. `resident_bytes` is the resident set. `footprint_bytes` is what the
//! process has dirtied whether it is resident, compressed or swapped out: on macOS
//! `ri_phys_footprint` (Activity Monitor's Memory column), on Linux `RssAnon` + `VmSwap`. RSS alone
//! under-reports a process the compressor or swap holds — the 2026-12-06 frozen-agent post-mortem.

use std::collections::{HashSet, VecDeque};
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
    platform::read_process(pid)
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
        Ok(ProcessTree {
            processes: platform::walk(roots)?,
        })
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

/// Breadth-first over `children_of`, every process read once: a root that has no process is
/// `NotFound`; a descendant that exits between being listed and being read is not in the tree.
fn collect_tree<F>(roots: &[u32], mut children_of: F) -> io::Result<Vec<ProcessReading>>
where
    F: FnMut(u32) -> io::Result<Vec<u32>>,
{
    let mut seen = HashSet::new();
    let mut frontier = VecDeque::new();
    for &root in roots {
        if seen.insert(root) {
            frontier.push_back(read_process(root)?);
        }
    }
    let mut processes = Vec::new();
    while let Some(reading) = frontier.pop_front() {
        for child in children_of(reading.pid)? {
            if seen.insert(child) {
                match read_process(child) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error),
                    Ok(descendant) => frontier.push_back(descendant),
                }
            }
        }
        processes.push(reading);
    }
    Ok(processes)
}

/// A `pbi_comm`-style NUL-terminated `c_char` array as a `String`, stopping at the NUL.
#[cfg(target_os = "macos")]
fn c_string(chars: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = chars
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `errno` after a failed libproc call as the contract's error kinds: a pid with no process is
/// `NotFound`, one this process may not inspect is `PermissionDenied`.
#[cfg(target_os = "macos")]
fn errno_to_io_error() -> io::Error {
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        Some(libc::ESRCH) => io::Error::from(io::ErrorKind::NotFound),
        Some(libc::EPERM) | Some(libc::EACCES) => {
            io::Error::from(io::ErrorKind::PermissionDenied)
        }
        _ => error,
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{c_string, collect_tree, errno_to_io_error, ProcessReading};
    use crate::process_stats::platform::timebase_ratio;
    use std::io;

    fn read_rusage(pid: u32) -> io::Result<libc::rusage_info_v4> {
        let mut info: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
        let read = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V4,
                &mut info as *mut libc::rusage_info_v4 as *mut libc::rusage_info_t,
            )
        };
        if read != 0 {
            return Err(errno_to_io_error());
        }
        Ok(info)
    }

    fn read_bsdinfo(pid: u32) -> io::Result<libc::proc_bsdinfo> {
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let written = unsafe {
            libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDTBSDINFO,
                0,
                &mut info as *mut libc::proc_bsdinfo as *mut libc::c_void,
                size,
            )
        };
        if written != size {
            return Err(errno_to_io_error());
        }
        Ok(info)
    }

    pub fn read_process(pid: u32) -> io::Result<ProcessReading> {
        let rusage = read_rusage(pid)?;
        let bsd = read_bsdinfo(pid)?;
        let ratio = timebase_ratio();
        Ok(ProcessReading {
            pid,
            ppid: bsd.pbi_ppid,
            command: c_string(&bsd.pbi_comm),
            resident_bytes: rusage.ri_resident_size,
            footprint_bytes: rusage.ri_phys_footprint,
            cpu_seconds: (rusage.ri_user_time + rusage.ri_system_time) as f64 * ratio
                / 1_000_000_000.0,
            reaped_children_cpu_seconds: (rusage.ri_child_user_time
                + rusage.ri_child_system_time)
                as f64
                * ratio
                / 1_000_000_000.0,
        })
    }

    /// The direct children of `pid`, read now. `proc_listchildpids` answers the **number of pids**
    /// written (verified against this SDK: a buffer call with 3 live children answered 3, not 12);
    /// its null-buffer form does not size the call, so the walk retries with a doubled buffer
    /// while children keep appearing.
    fn children_of(pid: u32) -> io::Result<Vec<u32>> {
        let mut capacity = 256usize;
        loop {
            let mut buffer = vec![0u32; capacity];
            let listed = unsafe {
                libc::proc_listchildpids(
                    pid as libc::c_int,
                    buffer.as_mut_ptr() as *mut libc::c_void,
                    (capacity * std::mem::size_of::<u32>()) as libc::c_int,
                )
            };
            if listed < 0 {
                return Err(errno_to_io_error());
            }
            let listed = listed as usize;
            if listed < capacity {
                buffer.truncate(listed);
                return Ok(buffer);
            }
            capacity *= 2;
        }
    }

    pub fn walk(roots: &[u32]) -> io::Result<Vec<ProcessReading>> {
        collect_tree(roots, children_of)
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{collect_tree, ProcessReading};
    use std::collections::HashMap;
    use std::io;

    /// `std` already maps ENOENT to `NotFound` and EPERM/EACCES to `PermissionDenied`; keep only
    /// the contract's kinds, without a path that would name a vanished file.
    fn contract_error(error: io::Error) -> io::Error {
        match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => {
                io::Error::from(error.kind())
            }
            _ => error,
        }
    }

    fn clock_ticks_per_second() -> f64 {
        let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks > 0 {
            ticks as f64
        } else {
            100.0
        }
    }

    /// One `NAME: value kB` line of `/proc/<pid>/status`, in bytes.
    fn status_kb_field(status: &str, name: &str) -> Option<u64> {
        status.lines().find_map(|line| {
            let value = line.strip_prefix(name)?;
            let value = value.strip_prefix(':')?;
            let value = value.trim().trim_end_matches(" kB").trim();
            value.parse().ok()
        })
    }

    pub fn read_process(pid: u32) -> io::Result<ProcessReading> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"))
            .map_err(contract_error)?;
        // After the comm (which may contain spaces and parentheses): fields[0] is field 3
        // (state); ppid is field 4, utime 14, stime 15, cutime 16, cstime 17.
        let after_comm = stat
            .rsplit_once(')')
            .map(|(_, rest)| rest)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "stat has no comm"))?;
        let fields: Vec<&str> = after_comm.split_whitespace().collect();
        let parse = |index: usize| -> io::Result<u64> {
            fields
                .get(index)
                .and_then(|field| field.parse().ok())
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "stat field missing"))
        };
        let ppid = u32::try_from(parse(1)?)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "ppid out of range"))?;
        let ticks = parse(11)? + parse(12)?;
        let reaped_ticks = parse(13)? + parse(14)?;
        let ticks_per_second = clock_ticks_per_second();

        // A kernel thread (or a process this one may not inspect) reports no Vm* fields at all:
        // the kernel's answer is zero.
        let status = std::fs::read_to_string(format!("/proc/{pid}/status"))
            .map_err(contract_error)?;
        let kb = |name: &str| status_kb_field(&status, name).unwrap_or(0) * 1024;
        let resident_bytes = kb("VmRSS");
        let footprint_bytes = kb("RssAnon") + kb("VmSwap");

        let command = std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .map_err(contract_error)?
            .trim_end_matches('\n')
            .to_string();

        Ok(ProcessReading {
            pid,
            ppid,
            command,
            resident_bytes,
            footprint_bytes,
            cpu_seconds: ticks as f64 / ticks_per_second,
            reaped_children_cpu_seconds: reaped_ticks as f64 / ticks_per_second,
        })
    }

    pub fn walk(roots: &[u32]) -> io::Result<Vec<ProcessReading>> {
        // One scan of `/proc` per walk, mapping every readable pid to its parent.
        // `/proc/<pid>/task/*/children` is not used: it needs `CONFIG_PROC_CHILDREN` and answers
        // per thread.
        let mut parent_of: HashMap<u32, u32> = HashMap::new();
        for entry in std::fs::read_dir("/proc")? {
            // An entry that vanishes between readdir and stat is a process that exited.
            let Ok(entry) = entry else { continue };
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
                if let Some(ppid) = stat_ppid(&stat) {
                    parent_of.insert(pid, ppid);
                }
            }
        }
        collect_tree(roots, move |pid| {
            Ok(parent_of
                .iter()
                .filter(|&(_, &parent)| parent == pid)
                .map(|(&child, _)| child)
                .collect())
        })
    }

    /// Field 4 of `/proc/<pid>/stat`, read after the comm (which may contain spaces).
    fn stat_ppid(stat: &str) -> Option<u32> {
        let after_comm = stat.rsplit_once(')')?.1;
        after_comm
            .split_whitespace()
            .nth(1)
            .and_then(|field| field.parse().ok())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use super::ProcessReading;
    use std::io;

    pub fn read_process(_pid: u32) -> io::Result<ProcessReading> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "process trees are not implemented on this platform",
        ))
    }

    pub fn walk(_roots: &[u32]) -> io::Result<Vec<ProcessReading>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "process trees are not implemented on this platform",
        ))
    }
}
