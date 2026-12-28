//! Adopting an already-spawned PTY master descriptor (e.g., handed over by `tddy-supervisor` via
//! `SCM_RIGHTS`) into `tddy-pty`'s `MasterPty` and `PtyRuntime` pipeline (`#supervised-rpi5 5/5`).

#![cfg(unix)]

use std::future::Future;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::pin::Pin;

use portable_pty::{MasterPty, PtySize};
use tddy_task_api::api::TaskStatus;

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
        let ws = libc::winsize {
            ws_row: size.rows,
            ws_col: size.cols,
            ws_xpixel: size.pixel_width,
            ws_ypixel: size.pixel_height,
        };
        // SAFETY: `TIOCSWINSZ` only reads `ws`.
        if unsafe { libc::ioctl(self.fd.as_raw_fd(), libc::TIOCSWINSZ as libc::c_ulong, &ws) } == -1
        {
            return Err(anyhow::anyhow!(
                "TIOCSWINSZ failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }

    fn get_size(&self) -> anyhow::Result<PtySize> {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: `TIOCGWINSZ` only writes `ws`.
        if unsafe {
            libc::ioctl(
                self.fd.as_raw_fd(),
                libc::TIOCGWINSZ as libc::c_ulong,
                &mut ws,
            )
        } == -1
        {
            return Err(anyhow::anyhow!(
                "TIOCGWINSZ failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(PtySize {
            rows: ws.ws_row,
            cols: ws.ws_col,
            pixel_width: ws.ws_xpixel,
            pixel_height: ws.ws_ypixel,
        })
    }

    fn try_clone_reader(&self) -> anyhow::Result<Box<dyn Read + Send>> {
        let cloned = self.fd.try_clone().map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Box::new(std::fs::File::from(cloned)))
    }

    fn take_writer(&self) -> anyhow::Result<Box<dyn Write + Send>> {
        let cloned = self.fd.try_clone().map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Box::new(std::fs::File::from(cloned)))
    }

    fn process_group_leader(&self) -> Option<libc::pid_t> {
        // SAFETY: `tcgetpgrp` only queries the terminal.
        let pgrp = unsafe { libc::tcgetpgrp(self.fd.as_raw_fd()) };
        if pgrp == -1 {
            None
        } else {
            Some(pgrp)
        }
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
