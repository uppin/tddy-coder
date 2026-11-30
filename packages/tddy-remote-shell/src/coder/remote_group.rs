//! The stop of a dropped Coder one-shot's remote process group.
//!
//! Dropping the local `coder` does not stop what it started: the workspace's command runs on as
//! its own process group to its own deadline — hours, for a clone. The one-shot's wrapper
//! ([`super::one_shot::bounded`]) writes the group into a file on the workspace as soon as the
//! command exists; the guard here reads it and ends the group when the call is dropped before
//! its command ended on its own.

use super::one_shot::KILL_GRACE_SECONDS;
use super::CoderShell;

/// Stops the command's process group on the workspace when the call is dropped before the
/// command ended on its own. The stop, a second `coder ssh` one-shot, reads the group from
/// `pgid_file` and ends it `TERM` first, [`KILL_GRACE_SECONDS`] later `KILL`, then removes the
/// file. A group already gone, or a file the wrapper has removed on its own end, stops nothing.
pub(super) struct RemoteGroupGuard {
    shell: CoderShell,
    pgid_file: String,
    /// `false` once the command ended on its own: there is nothing left to stop. Left `true` on
    /// a timed-out call too — harmless, for the file the wrapper removes only when the command
    /// has ended, and for the watchdog that may be late.
    pub(super) armed: bool,
}

impl RemoteGroupGuard {
    pub(super) fn new(shell: CoderShell, pgid_file: String) -> Self {
        Self {
            shell,
            pgid_file,
            armed: true,
        }
    }
}

impl Drop for RemoteGroupGuard {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let stop = format!(
            "f={q}; [ -s \"$f\" ] && g=$(cat \"$f\") && kill -s TERM -- -$g 2>/dev/null; \
             sleep {KILL_GRACE_SECONDS}; [ -n \"$g\" ] && kill -s KILL -- -$g 2>/dev/null; \
             rm -f \"$f\"",
            q = crate::shell_single_quote(&self.pgid_file),
        );
        let mut child = match self.shell.command(&stop).kill_on_drop(false).spawn() {
            Ok(child) => child,
            Err(error) => {
                log::warn!(
                    target: "tddy_remote_shell::coder",
                    "could not start the stop of a dropped call's process group: {error}"
                );
                return;
            }
        };
        // Reaped off this call's task, which the drop may be ending; the child is not killed on
        // the reaper's own drop.
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn(async move {
                let _ = child.wait().await;
            });
        }
    }
}
