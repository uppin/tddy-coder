//! The spawn worker as a process of its own: the host binary (`tddy-daemon`, `tddy-desktop`)
//! started again with [`WORKER_MODE_ARG`], reading requests on fd [`REQUEST_FD`] and writing lines
//! on fd [`RESPONSE_FD`].
//!
//! The worker is started by exec, not by a bare fork. A forked copy of the daemon could only be made
//! before tokio started — `fork` from a multi-threaded process can leave the child holding an
//! allocator or libc lock no surviving thread will release — so it was made once, and a worker that
//! died stayed dead until the daemon restarted (2026-12-26: a stray `pkill` SIGTERMed Tddy Desktop's
//! worker, and every clone after it failed). Between this fork and its exec the child runs only two
//! `dup2`s, which is sound from any process, so [`WorkerCommand::launch`] can start a worker at any
//! time, and `SpawnClient` starts a new one when the last one died.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tddy_git_exec_contract::GitProgram;

use super::wire::WorkerLine;
use super::PipeEnd;

/// The first argument that makes a host binary its own spawn worker. Host binaries call
/// [`serve_if_worker_invocation`] before they parse their own arguments.
pub const WORKER_MODE_ARG: &str = "--spawn-worker";

/// Names the git program the worker clones with (the daemon's resolved `GitProgram`).
const GIT_ARG: &str = "--git";

/// Names the highest level the worker forwards: the daemon's own `log::max_level()` when it started
/// the worker, so the worker sends no record the daemon would drop.
const MAX_LOG_LEVEL_ARG: &str = "--max-log-level";

/// The fd a worker process reads its requests on.
pub const REQUEST_FD: i32 = 3;

/// The fd a worker process writes its lines on.
pub const RESPONSE_FD: i32 = 4;

/// The worker's ends of its pipes are moved to fds at or above this one before the fork, so neither
/// `dup2` onto [`REQUEST_FD`] / [`RESPONSE_FD`] can overwrite the other's source.
#[cfg(unix)]
const HANDOFF_FD_FLOOR: i32 = 10;

/// How to start a spawn worker: the executable that serves [`WORKER_MODE_ARG`] and the git program
/// its clones run.
#[derive(Debug, Clone)]
pub struct WorkerCommand {
    program: PathBuf,
    git: GitProgram,
}

/// A worker that is running: its pid, the daemon's ends of its two pipes, and the process to reap.
pub(super) struct LaunchedWorker {
    pub(super) pid: u32,
    pub(super) request_writer: PipeEnd,
    pub(super) response_reader: PipeEnd,
    pub(super) child: std::process::Child,
}

impl WorkerCommand {
    /// A worker run by `program`, which must call [`serve_if_worker_invocation`] first thing in its
    /// `main`.
    pub fn new(program: impl Into<PathBuf>, git: GitProgram) -> Self {
        Self {
            program: program.into(),
            git,
        }
    }

    /// A worker run by the binary of this process — what `tddy-daemon` and `tddy-desktop` start.
    pub fn of_this_binary(git: GitProgram) -> anyhow::Result<Self> {
        Ok(Self::new(this_binary()?, git))
    }

    /// The executable a worker is started from.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Start a worker process, its pipes on [`REQUEST_FD`] / [`RESPONSE_FD`].
    #[cfg(unix)]
    pub(super) fn launch(&self) -> anyhow::Result<LaunchedWorker> {
        use std::os::fd::{AsRawFd, OwnedFd};
        use std::os::unix::process::CommandExt;

        let (request_reader, request_writer) =
            std::io::pipe().map_err(|e| anyhow::anyhow!("spawn worker request pipe: {e}"))?;
        let (response_reader, response_writer) =
            std::io::pipe().map_err(|e| anyhow::anyhow!("spawn worker response pipe: {e}"))?;
        // Every end is close-on-exec: the worker's two are dup'ed onto its fixed fds in the child,
        // which clears the flag on those copies only.
        let worker_requests = above_handoff_floor(OwnedFd::from(request_reader))?;
        let worker_responses = above_handoff_floor(OwnedFd::from(response_writer))?;
        let requests_fd = worker_requests.as_raw_fd();
        let responses_fd = worker_responses.as_raw_fd();

        let mut command = std::process::Command::new(&self.program);
        command
            .arg(WORKER_MODE_ARG)
            .arg(GIT_ARG)
            .arg(self.git.path())
            .arg(MAX_LOG_LEVEL_ARG)
            .arg(log::max_level().to_string())
            .stdin(std::process::Stdio::null());
        #[cfg(target_os = "linux")]
        if let Ok(name) = std::env::current_exe() {
            // `/proc/self/exe` is what runs; the worker is listed under the binary's own name.
            command.arg0(name);
        }
        // SAFETY: between fork and exec the child calls only `dup2`, which is async-signal-safe,
        // allocates nothing and takes no lock.
        unsafe {
            command.pre_exec(move || {
                if libc::dup2(requests_fd, REQUEST_FD) == -1
                    || libc::dup2(responses_fd, RESPONSE_FD) == -1
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().map_err(|e| {
            anyhow::anyhow!(
                "starting the spawn worker {} {WORKER_MODE_ARG}: {e}",
                self.program.display()
            )
        })?;
        // The worker holds its own ends now; the daemon keeping them would hide its death.
        drop(worker_requests);
        drop(worker_responses);
        Ok(LaunchedWorker {
            pid: child.id(),
            request_writer: PipeEnd(OwnedFd::from(request_writer)),
            response_reader: PipeEnd(OwnedFd::from(response_reader)),
            child,
        })
    }

    #[cfg(not(unix))]
    pub(super) fn launch(&self) -> anyhow::Result<LaunchedWorker> {
        anyhow::bail!(
            "a spawn worker process is not supported on this platform ({})",
            self.program.display()
        )
    }
}

/// The binary of this process, as a path a child can exec. On Linux `/proc/self/exe`, which names
/// the running image even after an upgrade replaced or removed the file it was started from, so a
/// new worker is never a different version than the daemon it serves.
fn this_binary() -> anyhow::Result<PathBuf> {
    if cfg!(target_os = "linux") {
        return Ok(PathBuf::from("/proc/self/exe"));
    }
    std::env::current_exe()
        .map_err(|e| anyhow::anyhow!("cannot name this binary to start a spawn worker from: {e}"))
}

/// `fd` moved to the lowest free fd at or above [`HANDOFF_FD_FLOOR`], still close-on-exec.
#[cfg(unix)]
fn above_handoff_floor(fd: std::os::fd::OwnedFd) -> anyhow::Result<std::os::fd::OwnedFd> {
    use std::os::fd::{AsRawFd, FromRawFd};

    let moved = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_DUPFD_CLOEXEC, HANDOFF_FD_FLOOR) };
    if moved == -1 {
        anyhow::bail!(
            "moving a spawn worker pipe above fd {HANDOFF_FD_FLOOR}: {}",
            std::io::Error::last_os_error()
        );
    }
    // SAFETY: `moved` was just returned by `F_DUPFD_CLOEXEC` and nothing else owns it.
    Ok(unsafe { std::os::fd::OwnedFd::from_raw_fd(moved) })
}

/// How a reaped worker ended, as the daemon's log and errors say it: `exited with code N` or
/// `was killed by SIGTERM (signal 15)`.
pub(super) fn describe_end(status: std::io::Result<std::process::ExitStatus>) -> String {
    let status = match status {
        Ok(status) => status,
        Err(e) => return format!("ended, and could not be reaped: {e}"),
    };
    if let Some(code) = status.code() {
        return format!("exited with code {code}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return format!("was killed by {} (signal {signal})", signal_name(signal));
        }
    }
    format!("ended ({status})")
}

#[cfg(unix)]
fn signal_name(signal: i32) -> &'static str {
    match signal {
        libc::SIGHUP => "SIGHUP",
        libc::SIGINT => "SIGINT",
        libc::SIGQUIT => "SIGQUIT",
        libc::SIGILL => "SIGILL",
        libc::SIGABRT => "SIGABRT",
        libc::SIGBUS => "SIGBUS",
        libc::SIGFPE => "SIGFPE",
        libc::SIGKILL => "SIGKILL",
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGPIPE => "SIGPIPE",
        libc::SIGTERM => "SIGTERM",
        _ => "a signal",
    }
}

/// When this process was started as a spawn worker ([`WORKER_MODE_ARG`]), serve as one and exit;
/// otherwise return at once, having done nothing.
///
/// Host binaries call this first thing in `main`, before they parse their own arguments, start a
/// logger, or start any thread.
pub fn serve_if_worker_invocation() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(WORKER_MODE_ARG)) {
        return;
    }
    let code = match WorkerArgs::parse(args).and_then(serve_as_worker_process) {
        Ok(()) => 0,
        Err(refusal) => {
            // Not under a TUI: a worker process writes nowhere else before it has its pipes.
            eprintln!("{WORKER_MODE_ARG}: {refusal}");
            2
        }
    };
    std::process::exit(code);
}

/// The arguments [`WorkerCommand::launch`] starts a worker with.
struct WorkerArgs {
    git: GitProgram,
    max_log_level: log::LevelFilter,
}

impl WorkerArgs {
    fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self, String> {
        let mut git = None;
        let mut max_log_level = log::LevelFilter::Info;
        while let Some(arg) = args.next() {
            let value = args
                .next()
                .ok_or_else(|| format!("{} needs a value", arg.to_string_lossy()))?;
            match arg.to_str() {
                Some(GIT_ARG) => git = Some(GitProgram::new(PathBuf::from(value))),
                Some(MAX_LOG_LEVEL_ARG) => {
                    max_log_level = value
                        .to_str()
                        .and_then(|level| level.parse().ok())
                        .ok_or_else(|| {
                            format!(
                                "{MAX_LOG_LEVEL_ARG} {}: not a log level",
                                value.to_string_lossy()
                            )
                        })?;
                }
                _ => return Err(format!("unknown argument {}", arg.to_string_lossy())),
            }
        }
        Ok(Self {
            git: git.ok_or_else(|| format!("{GIT_ARG} is required"))?,
            max_log_level,
        })
    }
}

#[cfg(unix)]
fn serve_as_worker_process(args: WorkerArgs) -> Result<(), String> {
    let request_reader = inherited_pipe_end(REQUEST_FD)?;
    let response_writer = Arc::new(Mutex::new(inherited_pipe_end(RESPONSE_FD)?));
    let logger: &'static PipeLogger = Box::leak(Box::new(PipeLogger {
        out: Arc::clone(&response_writer),
    }));
    log::set_logger(logger).map_err(|e| format!("installing the worker's logger: {e}"))?;
    log::set_max_level(args.max_log_level);
    super::serve::serve_on(args.git, request_reader, response_writer);
    Ok(())
}

#[cfg(not(unix))]
fn serve_as_worker_process(_args: WorkerArgs) -> Result<(), String> {
    Err("a spawn worker process is not supported on this platform".to_string())
}

/// The pipe end on `fd`, which the daemon handed this process. Marked close-on-exec here, so
/// nothing the worker execs holds it: the daemon sees the response pipe close the moment the
/// worker dies, however long its children run.
#[cfg(unix)]
fn inherited_pipe_end(fd: i32) -> Result<PipeEnd, String> {
    if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
        return Err(format!(
            "fd {fd} is not open: a spawn worker is started by the daemon, never by hand"
        ));
    }
    unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    // SAFETY: `fd` is open (checked above) and was handed to this process for the worker alone.
    Ok(unsafe { PipeEnd::from_raw_fd(fd) })
}

/// The worker process's logger: each record becomes a [`WorkerLine::Log`] on the response pipe,
/// which the daemon logs under the record's own target.
#[cfg(unix)]
struct PipeLogger {
    out: Arc<Mutex<PipeEnd>>,
}

#[cfg(unix)]
impl log::Log for PipeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = WorkerLine::Log {
            level: record.level().into(),
            target: record.target().to_string(),
            message: record.args().to_string(),
        };
        // A record that cannot be written has nowhere else to go: the daemon is gone.
        let _ = super::serve::write_line_quietly(&self.out, &line);
    }

    fn flush(&self) {}
}
