//! The handle a platform backend returns for the sandboxed child it spawned.
//!
//! The deep module's spawn code (`tddy-sandbox`, and the per-OS backends) builds this around the
//! `std::process::Child` it owns; a caller drives the child through it. It lives in this library —
//! it is a value a backend builds and a caller drives, and the callers that need only it must not
//! depend on the implementation.

use std::path::PathBuf;
use std::process::Child;

/// Handle to a running sandboxed child process.
pub struct SandboxHandle {
    child: Child,
    pub profile_path: PathBuf,
    pub grpc_socket_path: PathBuf,
    pub ready_marker_path: PathBuf,
}

impl SandboxHandle {
    pub fn new(
        child: Child,
        profile_path: PathBuf,
        grpc_socket_path: PathBuf,
        ready_marker_path: PathBuf,
    ) -> Self {
        Self {
            child,
            profile_path,
            grpc_socket_path,
            ready_marker_path,
        }
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn child_mut(&mut self) -> &mut Child {
        &mut self.child
    }

    pub fn into_child(self) -> Child {
        self.child
    }

    /// Take ownership of the child's piped stdin/stdout. Only `Some` when the spawning platform
    /// crate piped them (i.e. the command included `--stdio`) instead of routing stdout to an
    /// egress log — see `tddy-sandbox-darwin::spawn_plan`.
    pub fn take_stdio(&mut self) -> Option<(std::process::ChildStdin, std::process::ChildStdout)> {
        match (self.child.stdin.take(), self.child.stdout.take()) {
            (Some(stdin), Some(stdout)) => Some((stdin, stdout)),
            _ => None,
        }
    }

    /// If the sandboxed child has already exited, return a human-readable reason.
    ///
    /// Returns `None` while the child is still running. This is the key signal that was
    /// missing during the seatbelt SIGABRT investigation: a child that dies in `dyld`
    /// before `main()` never writes a ready marker, so a marker-only wait blocks for the
    /// full timeout instead of surfacing the abort. Decodes termination-by-signal and
    /// adds a hint for `SIGABRT` (abort trap 6 / exit 134), the classic signature of a
    /// dyld shared-cache read being denied by the SBPL profile.
    pub fn try_exit_diagnostic(&mut self) -> Option<String> {
        use std::os::unix::process::ExitStatusExt;
        let status = self.child.try_wait().ok().flatten()?;
        if let Some(signal) = status.signal() {
            let mut msg = format!(
                "sandboxed child (pid {}) terminated by signal {signal}",
                self.child.id()
            );
            if signal == 6 {
                msg.push_str(
                    " (SIGABRT / abort trap 6). This is typically dyld aborting in \
                     CacheFinder before main() because the SBPL profile does not permit \
                     reading the dyld shared cache — ensure the file-read allow-list \
                     includes (literal \"/\").",
                );
            }
            Some(msg)
        } else {
            Some(format!(
                "sandboxed child (pid {}) exited with code {:?}",
                self.child.id(),
                status.code()
            ))
        }
    }
}
