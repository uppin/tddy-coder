//! The session pointer (`#agent-tools 15/19`): how a `tddy-tools` a headless agent runs finds its
//! session without any `TDDY_*` variable in the agent's environment.
//!
//! Changeset: `docs/dev/changesets/2026-11-05-agent-tools-headless-driver.md`.
//!
//! Each session keeps its pointer as [`SESSION_POINTER_FILENAME`] inside its own directory under
//! `<tddy_home>` — never inside a repository — and exposes it to its agent through a per-session
//! `tddy-tools` wrapper on the agent's `PATH` ([`write_session_tools_wrapper`], placed in
//! [`SESSION_TOOLS_BIN_SUBDIR`] and prepended by [`prepend_path_entry`]). An MCP server is given
//! the pointer directly, as `--session-file` in its registration.
//! (`#session-isolation` 4/5).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Filename of a per-session pointer stored inside `<tddy_home>` (e.g.
/// `<tddy_data_dir>/sessions/<session_id>/session.json` or
/// `<tddy_data_dir>/headless/<conversation_id>/session.json`).
pub const SESSION_POINTER_FILENAME: &str = "session.json";

/// Subdirectory inside a session directory where the per-session `tddy-tools` `PATH` wrapper lives.
pub const SESSION_TOOLS_BIN_SUBDIR: &str = "bin";

/// The file name of the per-session `tddy-tools` wrapper inside [`SESSION_TOOLS_BIN_SUBDIR`].
pub const SESSION_TOOLS_WRAPPER_NAME: &str = "tddy-tools";

/// The mode the per-session wrapper is written with: the agent executes it from its `PATH`
/// (ignored where the platform has no executable bit).
const WRAPPER_FILE_MODE: u32 = 0o755;

/// What a `tddy-tools` run by a headless agent, or from the shell of a daemon-launched CLI agent,
/// needs to reach its session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPointer {
    /// The session's toolcall socket (what `TDDY_SOCKET` named); `None` for a session with no
    /// workflow listener whose pointer only carries [`Self::notify`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<PathBuf>,
    /// The repo the agent works in (what `TDDY_REPO_DIR` named).
    pub repo_dir: PathBuf,
    /// The session's directory (what `TDDY_SESSION_DIR` named); `None` for a session with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_dir: Option<PathBuf>,
    /// The remote tool environment (`RemoteToolEnv::env_pairs`), by variable name; empty for a
    /// session with no remote.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub remote: BTreeMap<String, String>,
    /// What `tddy-tools notify` reads its session from (`session_activity::notify_env`: the session
    /// id, OS user, hook token and daemon address), by variable name; empty for an agent that does
    /// not notify its operator. The agent process is never given these as variables
    /// (`#agent-tools 17/19`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notify: BTreeMap<String, String>,
    /// The process that owns the pointer's session, and the host it runs on (`#agent-tools 21/28`):
    /// a `tddy-tools` on that host refuses the pointer once the process is gone, and a backend does
    /// not overwrite a pointer a live owner holds for another session. `None` for a pointer written
    /// before owners were recorded, which is read as it always was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<SessionPointerOwner>,
}

/// The process a pointer's session is served by: the daemon for a pointer on its own host, the
/// agent on an ssh target for a pointer there (`#agent-tools 21/28`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionPointerOwner {
    /// Its pid, on [`Self::host`].
    pub pid: u32,
    /// The host the pid lives on, as that host names itself ([`this_host`]).
    pub host: String,
}

impl SessionPointerOwner {
    /// This process, on this host.
    pub fn this_process() -> Self {
        Self {
            pid: std::process::id(),
            host: this_host(),
        }
    }

    /// Whether the owner's pid lives on the host this process runs on — only then can its liveness,
    /// or the pointer's socket path, be checked here.
    pub fn is_on_this_host(&self) -> bool {
        self.host == this_host()
    }

    /// Whether the owner's process is still running. Only meaningful when
    /// [`Self::is_on_this_host`]: a pid says nothing on another host.
    pub fn is_running(&self) -> bool {
        let Ok(pid) = libc::pid_t::try_from(self.pid) else {
            return false;
        };
        // SAFETY: signal 0 only checks that the process exists and may be signalled.
        let status = unsafe { libc::kill(pid, 0) };
        // `EPERM`: it exists, and belongs to another user.
        status == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

/// The name this host gives itself (`gethostname`, as `hostname` prints it).
///
/// # Panics
///
/// When `gethostname` fails. Its only failures are a bad buffer address and a buffer shorter than
/// the host name; this one is 256 bytes, above every platform's `HOST_NAME_MAX` (64 on Linux, 255 on
/// macOS), so a failure is a broken invariant, not a host without a name to fall back from.
pub fn this_host() -> String {
    let mut buf = [0u8; 256];
    // SAFETY: `buf` is valid for `buf.len()` bytes; `gethostname` NUL-terminates within it or fails.
    let status = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
    assert_eq!(
        status,
        0,
        "gethostname failed with a buffer above HOST_NAME_MAX: {}",
        std::io::Error::last_os_error()
    );
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..len]).into_owned()
}

/// A pointer for another session is in the way: its owner is alive, so it is not overwritten
/// (`#agent-tools 21/28`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionPointerHeld {
    /// The pointer file.
    pub path: PathBuf,
    /// The socket the held pointer names.
    pub socket: Option<PathBuf>,
    /// Its live owner.
    pub owner: SessionPointerOwner,
}

impl std::fmt::Display for SessionPointerHeld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let socket = self
            .socket
            .as_deref()
            .map_or_else(|| "no socket".to_string(), |s| s.display().to_string());
        write!(
            f,
            "the session pointer {} is held by another live session (pid {} on {}, {socket}), and is not overwritten",
            self.path.display(),
            self.owner.pid,
            self.owner.host
        )
    }
}

impl std::error::Error for SessionPointerHeld {}

/// Why a pointer file that exists could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionPointerError {
    /// The file.
    pub path: PathBuf,
    /// What was wrong with it.
    pub reason: String,
}

impl std::fmt::Display for SessionPointerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the session pointer {} could not be read: {}",
            self.path.display(),
            self.reason
        )
    }
}

impl std::error::Error for SessionPointerError {}

/// Read the session pointer at the exact `path` (without walking ancestor directories).
/// Returns `Ok(None)` when `path` does not exist, or `Err(SessionPointerError)` on I/O or JSON
/// parse failure.
pub fn read_session_pointer(path: &Path) -> Result<Option<SessionPointer>, SessionPointerError> {
    read_session_pointer_on(&tddy_fs::DiskFs, path)
}

/// [`read_session_pointer`] through the filesystem port.
pub fn read_session_pointer_on(
    fs: &dyn tddy_fs::Fs,
    path: &Path,
) -> Result<Option<SessionPointer>, SessionPointerError> {
    let text = match fs.read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(SessionPointerError {
                path: path.to_path_buf(),
                reason: e.to_string(),
            })
        }
    };
    serde_json::from_str::<SessionPointer>(&text)
        .map(Some)
        .map_err(|e| SessionPointerError {
            path: path.to_path_buf(),
            reason: e.to_string(),
        })
}

/// Write an executable (`0755`) per-session `tddy-tools` wrapper script at `<bin_dir>/tddy-tools`
/// that `exec`s `real_tddy_tools` with `--session-file <pointer_path> "$@"`, returning the written
/// wrapper path.
pub fn write_session_tools_wrapper(
    bin_dir: &Path,
    real_tddy_tools: &Path,
    pointer_path: &Path,
) -> Result<PathBuf, SessionPointerError> {
    write_session_tools_wrapper_on(&tddy_fs::DiskFs, bin_dir, real_tddy_tools, pointer_path)
}

/// [`write_session_tools_wrapper`] through the filesystem port.
pub fn write_session_tools_wrapper_on(
    fs: &dyn tddy_fs::Fs,
    bin_dir: &Path,
    real_tddy_tools: &Path,
    pointer_path: &Path,
) -> Result<PathBuf, SessionPointerError> {
    let wrapper = bin_dir.join(SESSION_TOOLS_WRAPPER_NAME);
    let script = render_session_tools_wrapper(
        &real_tddy_tools.to_string_lossy(),
        &pointer_path.to_string_lossy(),
    );
    let io_error = |e: std::io::Error| SessionPointerError {
        path: wrapper.clone(),
        reason: e.to_string(),
    };
    fs.create_dir_all(bin_dir).map_err(io_error)?;
    fs.write_atomic(&wrapper, script.as_bytes(), Some(WRAPPER_FILE_MODE))
        .map_err(io_error)?;
    Ok(wrapper)
}

/// The POSIX shell body [`write_session_tools_wrapper`] writes, for a transport that carries the
/// bytes itself (an ssh target): `exec '<real_tddy_tools>' --session-file '<pointer_path>' "$@"`.
pub fn render_session_tools_wrapper(real_tddy_tools: &str, pointer_path: &str) -> String {
    format!(
        "#!/bin/sh\nexec {} --session-file {} \"$@\"\n",
        shell_single_quote(real_tddy_tools),
        shell_single_quote(pointer_path),
    )
}

/// Prepend `bin_dir` ahead of any existing `PATH` entry in `env`, or insert a `PATH` entry if none
/// is present.
pub fn prepend_path_entry(env: &mut Vec<(String, String)>, bin_dir: &Path) {
    let bin_dir = bin_dir.to_string_lossy().into_owned();
    match env.iter_mut().find(|(name, _)| name == "PATH") {
        Some((_, path)) => {
            if path.is_empty() {
                *path = bin_dir;
            } else {
                *path = format!("{bin_dir}:{path}");
            }
        }
        None => env.push(("PATH".to_string(), bin_dir)),
    }
}

/// One shell word holding `text`, single-quoted: the same quoting
/// (`tddy_git::ssh_exec::shell_single_quote`) the target-side installs use, over owned paths here
/// so this crate takes no new dependency for three lines.
fn shell_single_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\"'\"'"))
}
