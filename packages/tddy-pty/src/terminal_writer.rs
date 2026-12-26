//! The writer a PTY's stdin is pumped through.

use std::io::Write;
use std::os::fd::{FromRawFd, OwnedFd};

use portable_pty::MasterPty;

/// A writer to `master` that types only what is written to it: dropping it types nothing.
///
/// `portable_pty`'s own writer types a newline and the terminal's end-of-file character when it is
/// dropped. Whatever still reads the terminal takes them as the person's keys. A tmux server reads
/// its client's terminal itself, so a tab whose client is stopped submits a half-typed line in the
/// person's tmux session, and ends the shell there.
pub fn terminal_writer(master: &dyn MasterPty) -> anyhow::Result<Box<dyn Write + Send>> {
    let fd = master.as_raw_fd().ok_or_else(|| {
        anyhow::anyhow!("the terminal's master has no descriptor to write through")
    })?;
    // SAFETY: `fd` is the live descriptor `master` reported; `F_DUPFD_CLOEXEC` only duplicates it.
    let duplicated = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 0) };
    if duplicated < 0 {
        return Err(anyhow::anyhow!(
            "duplicating the terminal's descriptor failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    // A `File` on the duplicate types nothing when it is dropped. `F_DUPFD_CLOEXEC` sets
    // close-on-exec on the duplicate, so a child tddy spawns never inherits it.
    Ok(Box::new(std::fs::File::from(unsafe {
        OwnedFd::from_raw_fd(duplicated)
    })))
}
