//! When a process started — what tells a pid read earlier from whatever process the kernel gave
//! that pid to since (`#tab-hardening` 2/4). Read through `sysinfo`, so it is the same on macOS
//! and Linux; its resolution is the OS's start time in whole seconds.

/// When a process started, in whole seconds since the Unix epoch. Two readings of one process are
/// equal; a pid whose reading changed names another process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProcessStart(u64);

impl ProcessStart {
    /// The start a tmux main's roster node keeps (`tddy_core::tab_roster::START_PROPERTY`).
    #[must_use]
    pub const fn from_epoch_secs(secs: u64) -> Self {
        Self(secs)
    }

    /// Seconds since the Unix epoch, as the roster keeps them.
    #[must_use]
    pub const fn epoch_secs(self) -> u64 {
        self.0
    }
}

/// When the process `pid` started, or `None` when no process has that pid.
#[must_use]
pub fn process_start(pid: u32) -> Option<ProcessStart> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    system
        .process(pid)
        .map(|process| ProcessStart::from_epoch_secs(process.start_time()))
}

/// [`process_start`] of a process still running: `None` also for one that has exited and is not
/// reaped yet (a zombie), which `process_start` and `kill(pid, 0)` both still find.
#[must_use]
pub fn live_process_start(pid: u32) -> Option<ProcessStart> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    system
        .process(pid)
        .filter(|process| is_live(process))
        .map(|process| ProcessStart::from_epoch_secs(process.start_time()))
}

/// Whether the process group `pgid` still has a running member. Zombies do not count, which is why
/// `killpg(pgid, 0)` alone cannot answer: it succeeds while only zombies are left.
#[must_use]
pub fn group_has_live_member(pgid: i32) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    // SAFETY: signal 0 delivers nothing; it only asks whether the group has any member.
    let empty = unsafe { libc::killpg(pgid, 0) } != 0
        && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
    if empty {
        return false;
    }
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().iter().any(|(pid, process)| {
        // SAFETY: `getpgid` takes a plain pid and only reads the process table.
        is_live(process) && unsafe { libc::getpgid(pid.as_u32() as libc::pid_t) } == pgid
    })
}

fn is_live(process: &sysinfo::Process) -> bool {
    !matches!(
        process.status(),
        sysinfo::ProcessStatus::Zombie | sysinfo::ProcessStatus::Dead
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pid no process holds: a child that has been reaped.
    fn a_pid_with_no_process() -> u32 {
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        child.wait().unwrap();
        pid
    }

    #[test]
    fn a_live_process_has_a_start() {
        // Given
        let pid = std::process::id();

        // When
        let start = process_start(pid);

        // Then
        assert!(start.is_some(), "this test process has a start: {start:?}");
    }

    #[test]
    fn a_process_reads_the_same_start_each_time() {
        // Given
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        let pid = child.id();

        // When
        let readings = (process_start(pid), process_start(pid));
        child.kill().unwrap();
        child.wait().unwrap();

        // Then
        assert!(readings.0.is_some(), "the child has a start");
        assert_eq!(readings.0, readings.1);
    }

    #[test]
    fn a_process_started_now_reads_a_start_near_now() {
        // Given
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();

        // When
        let start = process_start(child.id());
        child.kill().unwrap();
        child.wait().unwrap();

        // Then
        let secs = start.expect("the child has a start").epoch_secs();
        assert!(
            secs + 2 >= now && secs <= now + 2,
            "started at {secs}, now is {now}"
        );
    }

    #[test]
    fn a_process_that_exited_and_is_not_reaped_is_not_live() {
        // Given a child that has exited, left unreaped: a zombie
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let pid = child.id();
        // SAFETY: waits for this test's own child; `WNOWAIT` leaves it to `child.wait` to reap.
        let waited = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            libc::waitid(libc::P_PID, pid, &mut info, libc::WEXITED | libc::WNOWAIT)
        };
        assert_eq!(waited, 0, "the child exited");

        // When
        let live = live_process_start(pid);
        child.wait().unwrap();

        // Then
        assert_eq!(live, None);
    }

    #[test]
    fn a_running_process_is_live_with_its_start() {
        // Given
        let pid = std::process::id();

        // When
        let live = live_process_start(pid);

        // Then
        assert_eq!(live, process_start(pid));
    }

    #[test]
    fn a_pid_with_no_process_has_no_start() {
        // Given
        let pid = a_pid_with_no_process();

        // When
        let start = process_start(pid);

        // Then
        assert_eq!(start, None);
    }
}
