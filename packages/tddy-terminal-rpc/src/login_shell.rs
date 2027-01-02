//! Which shell a `StartTerminalSession` terminal runs.
//!
//! Moved out of `tddy-daemon`'s `pty_runtime.rs` by `#unbundle` node 6: it is a passwd lookup with
//! no daemon state behind it, and it answers a question this crate's
//! [`StartTerminalSession`](tddy_terminal_rpc_interface::proto::terminal_session::TerminalSessionService::start_terminal_session)
//! handler asks — so the host's [`TerminalRoster`](crate::service::TerminalRoster) is handed a
//! resolved shell path and only has to spawn it.
//!
//! The `os_user` spawn wrapper (`PtyRuntime`/`PtySpawnSpec`, which front-load a `setpriv`
//! privilege drop) is `tddy-cli-sessions`' `pty_runtime`, so this lookup needs none of it.

use crate::api::LoginShells;

/// The shell a login terminal for `os_user` runs: their passwd `pw_shell`, else the serving
/// process's `$SHELL`, else [`DEFAULT_LOGIN_SHELL`].
///
/// The passwd entry is preferred over `$SHELL` because a daemon started by systemd or nix has a
/// `$SHELL` of its own that is not the target user's interactive shell — a terminal opened with it
/// would come up in the wrong shell with none of the user's rc files.
/// The shell used when neither the passwd entry nor `$SHELL` names one. Named rather than inlined
/// because it is an absolute path this crate *assumes* exists: a host without it (a minimal Nix
/// closure, Alpine's busybox-only base) fails the spawn, and the failure should point here.
pub const DEFAULT_LOGIN_SHELL: &str = "/bin/bash";

#[must_use]
pub fn login_shell_for(os_user: &str) -> String {
    login_shell_for_os_user(os_user)
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| DEFAULT_LOGIN_SHELL.to_string())
}

/// This host's [`LoginShells`]: [`login_shell_for`], from the passwd database and `$SHELL`.
pub struct OsLoginShells;

impl LoginShells for OsLoginShells {
    fn login_shell_for(&self, os_user: &str) -> String {
        login_shell_for(os_user)
    }
}

/// The login shell (`pw_shell`) of `os_user` from the passwd database, or `None` when the entry is
/// missing, has no shell, or has one that refuses logins (`/usr/sbin/nologin`, `/bin/false`).
#[cfg(unix)]
#[must_use]
pub fn login_shell_for_os_user(os_user: &str) -> Option<String> {
    let mut passwd = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut buf = vec![0u8; 16384];
    let mut result = std::ptr::null_mut();
    let name = std::ffi::CString::new(os_user).ok()?;
    let ret = unsafe {
        libc::getpwnam_r(
            name.as_ptr(),
            passwd.as_mut_ptr(),
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            &mut result,
        )
    };
    if ret != 0 || result.is_null() {
        return None;
    }
    let passwd = unsafe { &*result };
    if passwd.pw_shell.is_null() {
        return None;
    }
    let shell = unsafe { std::ffi::CStr::from_ptr(passwd.pw_shell) }
        .to_string_lossy()
        .into_owned();
    if shell.is_empty() || shell.ends_with("/nologin") || shell.ends_with("/false") {
        None
    } else {
        Some(shell)
    }
}

#[cfg(not(unix))]
#[must_use]
pub fn login_shell_for_os_user(_os_user: &str) -> Option<String> {
    None
}
