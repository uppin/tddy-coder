//! The host's process table, as the two probes a session's shutdown needs: whether a pid is
//! alive, and the signal it is delivered. The port the guide calls `ProcessProbe { alive, signal }`
//! — free functions rather than a trait, because they are stateless `kill(2)` semantics with no
//! session, disk or config state behind them: there is one process table on the host, and this is
//! the one reading of it every caller shares.
//!
//! `is_pid_alive` treats `EPERM` from `kill(pid, 0)` as alive so a supervised daemon running under
//! its own service account does not misclassify another user's live process as dead.

use tddy_rpc::Status;

/// Interpret the raw return value and errno of `kill(pid, 0)`: `0` means the process exists and
/// the caller may signal it; `-1` with `EPERM` means the process exists and belongs to another
/// OS user (normal on a supervised host where the daemon runs under its own service account).
#[cfg(unix)]
pub fn is_pid_alive_from_kill_result(ret: i32, errno: Option<i32>) -> bool {
    ret == 0 || errno == Some(libc::EPERM)
}

/// Check if a process with the given PID is alive (same semantics as listing sessions).
#[cfg(unix)]
pub fn is_pid_alive(pid: u32) -> bool {
    let ret = unsafe { libc::kill(pid as i32, 0) };
    let errno = (ret != 0)
        .then(|| std::io::Error::last_os_error().raw_os_error())
        .flatten();
    is_pid_alive_from_kill_result(ret, errno)
}

/// Non-Unix stub: treat every PID as not alive so `is_active` is always false in listings.
/// Session delete therefore does not use `kill(2)` semantics; callers on non-Unix targets should
/// treat process state as best-effort only.
#[cfg(not(unix))]
pub fn is_pid_alive(_pid: u32) -> bool {
    false
}

/// Deliver `sig` to `pid`. A process that is already gone (`ESRCH`) is a success: the caller
/// asked for it to stop, and it has.
#[cfg(unix)]
pub fn signal_pid(pid: i32, sig: libc::c_int) -> Result<(), Status> {
    let ret = unsafe { libc::kill(pid, sig) };
    if ret == 0 {
        return Ok(());
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::ESRCH) {
        return Ok(());
    }
    Err(Status::internal(format!("kill(pid, signal {sig}): {err}")))
}
