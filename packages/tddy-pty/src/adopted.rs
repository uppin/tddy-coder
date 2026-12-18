//! Adopting an already-spawned PTY master descriptor (e.g., handed over by `tddy-supervisor` via
//! `SCM_RIGHTS`) into `tddy-pty`'s `MasterPty` and `PtyRuntime` pipeline (`#supervised-rpi5 5/5`).

#![cfg(unix)]

use std::future::Future;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::pin::Pin;

use portable_pty::{MasterPty, PtySize};
use tddy_task::TaskStatus;

/// A PTY master descriptor adopted from an external broker (such as `tddy-supervisor::SpawnPty`),
/// implementing [`portable_pty::MasterPty`] via `TIOCSWINSZ`/`TIOCGWINSZ` and duplicated file
/// descriptors for reader/writer halves.
pub struct AdoptedPtyMaster {
    fd: OwnedFd,
}

impl AdoptedPtyMaster {
    /// Wrap an owned PTY master file descriptor.
    #[must_use]
    pub fn from_owned_fd(fd: OwnedFd) -> Self {
        Self { fd }
    }
}

impl MasterPty for AdoptedPtyMaster {
    fn resize(&self, size: PtySize) -> anyhow::Result<()> {
        // TODO(supervised-pty-spawn): implement `ioctl(self.fd.as_raw_fd(), libc::TIOCSWINSZ, &ws)`.
        let _ = (&self.fd, size);
        anyhow::bail!("AdoptedPtyMaster::resize not implemented")
    }

    fn get_size(&self) -> anyhow::Result<PtySize> {
        // TODO(supervised-pty-spawn): implement `ioctl(self.fd.as_raw_fd(), libc::TIOCGWINSZ, &mut ws)`.
        let _ = &self.fd;
        anyhow::bail!("AdoptedPtyMaster::get_size not implemented")
    }

    fn try_clone_reader(&self) -> anyhow::Result<Box<dyn Read + Send>> {
        // TODO(supervised-pty-spawn): implement `self.fd.try_clone()` into `std::fs::File`.
        let _ = &self.fd;
        anyhow::bail!("AdoptedPtyMaster::try_clone_reader not implemented")
    }

    fn take_writer(&self) -> anyhow::Result<Box<dyn Write + Send>> {
        // TODO(supervised-pty-spawn): implement `self.fd.try_clone()` into `std::fs::File`.
        let _ = &self.fd;
        anyhow::bail!("AdoptedPtyMaster::take_writer not implemented")
    }

    fn process_group_leader(&self) -> Option<libc::pid_t> {
        // TODO(supervised-pty-spawn): implement `libc::tcgetpgrp(self.fd.as_raw_fd())`.
        let _ = &self.fd;
        None
    }

    fn as_raw_fd(&self) -> Option<RawFd> {
        Some(self.fd.as_raw_fd())
    }

    fn tty_name(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// Everything [`crate::PtyRuntime::adopt_with_exit_hook`] needs to register and pump an
/// externally-spawned PTY process.
pub struct AdoptedPtySpec {
    pub session_id: String,
    pub terminal_id: String,
    pub kind: String,
    pub pid: u32,
    pub master_fd: OwnedFd,
    pub initial_size: PtySize,
    /// Resolves with the child's terminal [`TaskStatus`] once the child exits.
    pub exit_future: Pin<Box<dyn Future<Output = TaskStatus> + Send>>,
    /// Invoked when the task is cancelled (e.g. calls `SupervisorClient::stop_session(pid)`).
    pub stop_hook: Box<dyn FnOnce() -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>,
}
