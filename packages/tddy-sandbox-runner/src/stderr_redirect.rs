//! The stderr redirect this process was given by its binary: how `--stdio` keeps stderr off the
//! terminal while stdin/stdout carry RPC framing.

use std::os::unix::io::RawFd;
use std::path::Path;
use std::sync::OnceLock;

/// Makes `target_fd` an alias of the file at the path, creating or truncating it.
pub type StderrRedirect = fn(RawFd, &Path) -> std::io::Result<()>;

static STDERR_REDIRECT: OnceLock<StderrRedirect> = OnceLock::new();

/// Hand this process's stderr redirect to the sandbox runner.
///
/// The binary calls this once at startup, because it is the one that chooses the implementation —
/// this library names none. A second installation is refused with the redirect it offered.
pub fn install_stderr_redirect(redirect: StderrRedirect) -> Result<(), StderrRedirect> {
    STDERR_REDIRECT.set(redirect)
}

/// The installed redirect.
pub(crate) fn stderr_redirect() -> Option<StderrRedirect> {
    STDERR_REDIRECT.get().copied()
}
