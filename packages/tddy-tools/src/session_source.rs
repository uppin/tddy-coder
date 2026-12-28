//! Where a `tddy-tools` process finds the session it reports to (`#agent-tools 15/19`).
//!
//! Changeset: `docs/dev/changesets/2026-11-05-agent-tools-headless-driver.md`.
//!
//! A `tddy-tools` process finds its session in this order (`#session-isolation` 4/5):
//!
//! 1. an explicit `--socket <path>`;
//! 2. an explicit `--session-file <path>`, read directly without walking ancestor directories
//!    (what the per-session `bin/tddy-tools` wrapper on the agent's `PATH` passes);
//! 3. session-naming environment variables (`TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`,
//!    `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`, trimmed non-empty).
//!
//! A `.tddy/session.json` in the working directory or above it is never consulted: session
//! pointers live under `<tddy_home>`, never in a repository.
//!
//! When none names a session, resolution returns [`SessionNotFound::Nowhere`], never a silent
//! local run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tddy_core::session_pointer::SessionPointerOwner;

/// Which of the three sources named the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionSource {
    /// `--socket <path>`.
    Arg,
    /// The pointer file at this path.
    PointerFile(PathBuf),
    /// `TDDY_SOCKET` (with `TDDY_SESSION_DIR`).
    Env,
}

/// The session a `tddy-tools` process reports to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSession {
    /// The toolcall socket; `None` for a pointer that carries only the notify session.
    pub socket: Option<PathBuf>,
    /// The repository the session works in, where the source names one (the pointer does).
    pub repo_dir: Option<PathBuf>,
    /// The session directory, where the source names one.
    pub session_dir: Option<PathBuf>,
    /// The remote tool environment the pointer carries, by variable name; empty otherwise.
    pub remote: BTreeMap<String, String>,
    /// What `tddy-tools notify` reads its session from, as the pointer carries it; empty otherwise.
    pub notify: BTreeMap<String, String>,
    pub source: SessionSource,
}

/// Why no session was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionNotFound {
    /// None of the three sources names one; `cwd` is where the pointer search started.
    Nowhere { cwd: PathBuf },
    /// A pointer file exists but cannot be used — never skipped for the next source.
    UnreadablePointer {
        path: PathBuf,
        cause: UnreadablePointerCause,
    },
}

/// Why a pointer file that exists names no session to report to (`#agent-tools 21/28`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnreadablePointerCause {
    /// It could not be read, or does not parse.
    Invalid(String),
    /// Its owner runs on this host, and is no longer running.
    OwnerGone { owner: SessionPointerOwner },
    /// Its owner runs on this host, and the socket it names does not exist.
    SocketMissing { socket: PathBuf },
}

impl std::fmt::Display for UnreadablePointerCause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UnreadablePointerCause::Invalid(reason) => f.write_str(reason),
            UnreadablePointerCause::OwnerGone { owner } => write!(
                f,
                "the session that wrote it (pid {} on {}) is no longer running",
                owner.pid, owner.host
            ),
            UnreadablePointerCause::SocketMissing { socket } => {
                write!(
                    f,
                    "the socket it names, {}, does not exist",
                    socket.display()
                )
            }
        }
    }
}

impl std::fmt::Display for SessionNotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionNotFound::Nowhere { cwd } => write!(
                f,
                "no session to report to: pass --socket <path> or --session-file <path>, or set one \
                 of TDDY_REMOTE_SESSION_ID, TDDY_REMOTE_DAEMON_SOCKET, TDDY_SANDBOX_TOOL_IPC, \
                 TDDY_SESSION_ID, TDDY_SOCKET (from {})",
                cwd.display()
            ),
            SessionNotFound::UnreadablePointer { path, cause } => write!(
                f,
                "the session pointer {} could not be read: {cause}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SessionNotFound {}

/// The session for a process given `explicit_socket` (`--socket`), running in `cwd`, whose
/// environment is `env`.
pub fn resolve_session(
    fs: &dyn tddy_fs_contract::Fs,
    explicit_socket: Option<&Path>,
    cwd: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<ResolvedSession, SessionNotFound> {
    resolve_session_with_file(fs, explicit_socket, None, cwd, env)
}

/// Validates that `pointer` is usable on this host and converts it into a [`ResolvedSession`].
fn resolve_pointer(
    path: PathBuf,
    pointer: tddy_core::session_pointer::SessionPointer,
) -> Result<ResolvedSession, SessionNotFound> {
    if let Some(cause) = unusable_on_this_host(&pointer) {
        return Err(SessionNotFound::UnreadablePointer { path, cause });
    }
    Ok(ResolvedSession {
        socket: pointer.socket,
        repo_dir: Some(pointer.repo_dir),
        session_dir: pointer.session_dir,
        remote: pointer.remote,
        notify: pointer.notify,
        source: SessionSource::PointerFile(path),
    })
}

/// Why `pointer` cannot be used from this host, when its owner runs here: the owner is gone, or
/// the socket it names does not exist. An owner on another host (an ssh target) is not checked —
/// its pid and its socket path are that host's — and neither is a pointer without an owner.
fn unusable_on_this_host(
    pointer: &tddy_core::session_pointer::SessionPointer,
) -> Option<UnreadablePointerCause> {
    let owner = pointer
        .owner
        .as_ref()
        .filter(|owner| owner.is_on_this_host())?;
    if !owner.is_running() {
        return Some(UnreadablePointerCause::OwnerGone {
            owner: owner.clone(),
        });
    }
    pointer
        .socket
        .as_ref()
        .filter(|socket| !socket.exists())
        .map(|socket| UnreadablePointerCause::SocketMissing {
            socket: socket.clone(),
        })
}

/// The variable naming the session socket.
const SOCKET_VARIABLE: &str = "TDDY_SOCKET";

/// Environment variables that name a session when non-empty after trimming.
const ENV_SESSION_VARIABLES: [&str; 5] = [
    "TDDY_REMOTE_SESSION_ID",
    "TDDY_REMOTE_DAEMON_SOCKET",
    "TDDY_SANDBOX_TOOL_IPC",
    "TDDY_SESSION_ID",
    SOCKET_VARIABLE,
];

fn non_empty_env(env: &dyn Fn(&str) -> Option<String>, name: &str) -> Option<String> {
    env(name)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// The session for a process given `explicit_socket` (`--socket`), `explicit_session_file`
/// (`--session-file`), running in `cwd`, whose environment is `env`: checks `--socket`,
/// `--session-file`, then session-naming environment variables (`TDDY_REMOTE_SESSION_ID`,
/// `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`).
/// A `.tddy/session.json` in `cwd` or above it is never consulted (`#session-isolation` 4/5).
pub fn resolve_session_with_file(
    fs: &dyn tddy_fs_contract::Fs,
    explicit_socket: Option<&Path>,
    explicit_session_file: Option<&Path>,
    cwd: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<ResolvedSession, SessionNotFound> {
    if let Some(socket) = explicit_socket {
        return Ok(ResolvedSession {
            socket: Some(socket.to_path_buf()),
            repo_dir: None,
            session_dir: None,
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Arg,
        });
    }
    if let Some(path) = explicit_session_file {
        let pointer =
            tddy_core::session_pointer::read_session_pointer_on(fs, path).map_err(|e| {
                SessionNotFound::UnreadablePointer {
                    path: e.path,
                    cause: UnreadablePointerCause::Invalid(e.reason),
                }
            })?;
        return match pointer {
            Some(pointer) => resolve_pointer(path.to_path_buf(), pointer),
            None => Err(SessionNotFound::UnreadablePointer {
                path: path.to_path_buf(),
                cause: UnreadablePointerCause::Invalid("the file does not exist".to_string()),
            }),
        };
    }
    if ENV_SESSION_VARIABLES
        .iter()
        .any(|name| non_empty_env(env, name).is_some())
    {
        return Ok(ResolvedSession {
            socket: non_empty_env(env, SOCKET_VARIABLE).map(PathBuf::from),
            repo_dir: None,
            session_dir: non_empty_env(env, "TDDY_SESSION_DIR").map(PathBuf::from),
            remote: BTreeMap::new(),
            notify: BTreeMap::new(),
            source: SessionSource::Env,
        });
    }
    Err(SessionNotFound::Nowhere {
        cwd: cwd.to_path_buf(),
    })
}

/// The session this process reports to: [`resolve_session_with_file`] from its cwd and its
/// environment.
pub fn resolve_current_session_with_file(
    fs: &dyn tddy_fs_contract::Fs,
    explicit_socket: Option<&Path>,
    explicit_session_file: Option<&Path>,
) -> Result<ResolvedSession, SessionNotFound> {
    let cwd = std::env::current_dir().map_err(|e| SessionNotFound::UnreadablePointer {
        path: PathBuf::from("."),
        cause: UnreadablePointerCause::Invalid(format!(
            "the working directory cannot be read: {e}"
        )),
    })?;
    resolve_session_with_file(fs, explicit_socket, explicit_session_file, &cwd, &|name| {
        std::env::var(name).ok()
    })
}

/// The session this process reports to: [`resolve_session`] from its cwd and its environment.
pub fn resolve_current_session(
    fs: &dyn tddy_fs_contract::Fs,
    explicit_socket: Option<&Path>,
) -> Result<ResolvedSession, SessionNotFound> {
    resolve_current_session_with_file(fs, explicit_socket, None)
}

/// Makes `session` this process's own environment — `TDDY_SOCKET`, `TDDY_SESSION_DIR`,
/// `TDDY_REPO_DIR`, the `TDDY_REMOTE_*` pair and the notify session `tddy-tools notify` reads — so
/// the code that reads them (the MCP server's relays and path rules, the session tool client, the
/// notify command) finds the session whichever source named it.
/// Called once, at startup, before the async runtime starts a thread — writing the environment
/// while another thread reads it is unsound. The agent that ran this process never had these
/// variables, and a command it runs through the exec tools is started without them.
pub fn adopt_session(session: &ResolvedSession) {
    for (name, value) in session_environment(session) {
        std::env::set_var(name, value);
    }
}

/// The variables [`adopt_session`] sets for `session`. Of a pointer's `notify` map, only the names
/// `tddy-tools notify` reads: a pointer is a file named by `--session-file`, and must not be
/// able to set `PATH` or anything else in this process.
pub fn session_environment(session: &ResolvedSession) -> Vec<(String, String)> {
    let path = |path: &Path| path.to_string_lossy().into_owned();
    let mut env = Vec::new();
    if let Some(socket) = &session.socket {
        env.push((SOCKET_VARIABLE.to_string(), path(socket)));
    }
    if let Some(dir) = &session.session_dir {
        env.push(("TDDY_SESSION_DIR".to_string(), path(dir)));
    }
    if let Some(repo) = &session.repo_dir {
        env.push(("TDDY_REPO_DIR".to_string(), path(repo)));
    }
    env.extend(session.remote.clone());
    env.extend(
        session
            .notify
            .iter()
            .filter(|(name, _)| NOTIFY_VARIABLES.contains(&name.as_str()))
            .map(|(name, value)| (name.clone(), value.clone())),
    );
    env
}

/// What a pointer's `notify` may set: [`tddy_service_interface::session_activity::notify_env`]'s names.
const NOTIFY_VARIABLES: [&str; 5] = [
    tddy_service_interface::session_activity::notify_env::SESSION_ID,
    tddy_service_interface::session_activity::notify_env::OS_USER,
    tddy_service_interface::session_activity::notify_env::HOOK_TOKEN,
    tddy_service_interface::session_activity::notify_env::DAEMON_URL,
    tddy_service_interface::session_activity::notify_env::DAEMON_SOCKET,
];
