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
        platform::sample()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::ProcessSnapshot;
    use std::io;

    fn page_size() -> u64 {
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        if size > 0 {
            size as u64
        } else {
            4096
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

    fn count_dir_entries(path: &str) -> io::Result<u64> {
        Ok(std::fs::read_dir(path)?.count() as u64)
    }

    pub fn sample() -> io::Result<ProcessSnapshot> {
        let statm = std::fs::read_to_string("/proc/self/statm")?;
        let resident_pages: u64 = statm
            .split_whitespace()
            .nth(1)
            .and_then(|field| field.parse().ok())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "statm has no resident field")
            })?;
        let status = std::fs::read_to_string("/proc/self/status")?;
        let threads: u64 = status
            .lines()
            .find_map(|line| line.strip_prefix("Threads:"))
            .and_then(|value| value.trim().parse().ok())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "status has no Threads field")
            })?;
        let stat = std::fs::read_to_string("/proc/self/stat")?;
        let after_comm = stat.rsplit_once(')').map(|(_, rest)| rest).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "stat has no comm terminator")
        })?;
        let fields: Vec<&str> = after_comm.split_whitespace().collect();
        // fields[0] is field 3 (state); utime is field 14, stime field 15.
        let parse_ticks = |index: usize| -> io::Result<u64> {
            fields
                .get(index)
                .and_then(|field| field.parse().ok())
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "stat cpu field missing"))
        };
        let ticks = parse_ticks(11)? + parse_ticks(12)?;
        Ok(ProcessSnapshot {
            resident_bytes: resident_pages * page_size(),
            open_fds: count_dir_entries("/proc/self/fd")?,
            threads,
            cpu_seconds: ticks as f64 / clock_ticks_per_second(),
        })
    }
}

#[cfg(target_os = "macos")]
pub(crate) mod platform {
    use super::ProcessSnapshot;
    use std::io;

    fn count_dir_entries(path: &str) -> io::Result<u64> {
        Ok(std::fs::read_dir(path)?.count() as u64)
    }

    #[repr(C)]
    struct MachTimebaseInfo {
        numer: u32,
        denom: u32,
    }

    extern "C" {
        fn mach_timebase_info(info: *mut MachTimebaseInfo) -> i32;
    }

    /// `mach_timebase_info` ratio converting mach absolute time units to nanoseconds.
    /// Declared directly: `libc`'s binding is deprecated in favour of a crate this change
    /// does not add. Shared with `process_tree`, whose `rusage_info_v4` times are mach
    /// absolute units too.
    pub(crate) fn timebase_ratio() -> f64 {
        let mut info = MachTimebaseInfo { numer: 0, denom: 0 };
        let result = unsafe { mach_timebase_info(&mut info) };
        if result == 0 && info.denom != 0 {
            f64::from(info.numer) / f64::from(info.denom)
        } else {
            1.0
        }
    }

    pub fn sample() -> io::Result<ProcessSnapshot> {
        let mut task_info = libc::proc_taskinfo {
            pti_virtual_size: 0,
            pti_resident_size: 0,
            pti_total_user: 0,
            pti_total_system: 0,
            pti_threads_user: 0,
            pti_threads_system: 0,
            pti_policy: 0,
            pti_faults: 0,
            pti_pageins: 0,
            pti_cow_faults: 0,
            pti_messages_sent: 0,
            pti_messages_received: 0,
            pti_syscalls_mach: 0,
            pti_syscalls_unix: 0,
            pti_csw: 0,
            pti_threadnum: 0,
            pti_numrunning: 0,
            pti_priority: 0,
        };
        let size = std::mem::size_of::<libc::proc_taskinfo>() as i32;
        let written = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDTASKINFO,
                0,
                &mut task_info as *mut libc::proc_taskinfo as *mut libc::c_void,
                size,
            )
        };
        if written != size {
            return Err(io::Error::last_os_error());
        }
        let cpu_ticks = task_info.pti_total_user + task_info.pti_total_system;
        let cpu_seconds = cpu_ticks as f64 * timebase_ratio() / 1_000_000_000.0;
        Ok(ProcessSnapshot {
            resident_bytes: task_info.pti_resident_size,
            open_fds: count_dir_entries("/dev/fd")?,
            threads: u64::from(task_info.pti_threadnum as u32),
            cpu_seconds,
        })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use super::ProcessSnapshot;
    use std::io;

    pub fn sample() -> io::Result<ProcessSnapshot> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "process stats are not implemented on this platform",
        ))
    }
}
