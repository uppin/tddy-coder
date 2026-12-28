//! Told about a command's output while it runs, before it ends.

/// Told about a command's output while
/// [`RemoteShell::exec_observed`](crate::RemoteShell::exec_observed) runs it, before it ends.
pub trait ExecObserver: Send + Sync {
    /// One whole line the command wrote to its stderr, without its line ending (`\n` or `\r\n`).
    /// A transport that merges stderr into stdout (a Coder pty) reports the merged lines. A
    /// transport's own lines (a one-shot's start marker) are never reported.
    fn stderr_line(&self, line: &str);
}
