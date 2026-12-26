//! The writer a PTY's stdin is pumped through.

use std::io::Write;

use portable_pty::MasterPty;

/// A writer to `master` that types only what is written to it: dropping it types nothing.
///
/// `portable_pty`'s own writer types a newline and the terminal's end-of-file character when it is
/// dropped. Whatever still reads the terminal takes them as the person's keys. A tmux server reads
/// its client's terminal itself, so a tab whose client is stopped submits a half-typed line in the
/// person's tmux session, and ends the shell there.
pub fn terminal_writer(master: &dyn MasterPty) -> anyhow::Result<Box<dyn Write + Send>> {
    // TODO: write through a duplicate of the master's descriptor instead of portable_pty's writer
    master.take_writer()
}
