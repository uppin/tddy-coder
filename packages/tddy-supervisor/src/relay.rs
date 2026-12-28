//! Relaying a spawned child's stdio over a unix socket the caller owns.
//!
//! The daemon talks to a spawned child over stdin/stdout, and on a supervised host the daemon
//! cannot start that child as another OS user itself. [`SpawnRelayed`](crate::request::SpawnRelayedRequest)
//! starts it here instead and this module carries its bytes: the caller listens on a socket *path*
//! (a path crosses a process boundary, a file descriptor does not), the supervisor connects to it,
//! and the child's stdout goes out over that connection while whatever comes in goes to its stdin.
//!
//! The supervisor is root and connects to a path the caller named, so the connection is the
//! dangerous part, and two checks stand between a compromised caller and an arbitrary socket:
//!
//! 1. before connecting, the path must be a socket **owned by the caller's uid** (`lstat`, so a
//!    symlink is not followed to somebody else's socket);
//! 2. after connecting, the listener's `SO_PEERCRED` uid must be the caller's uid again, which
//!    closes the window between the check and the connect.
//!
//! Either failure is [`SupervisorError::Denied`], opaque like every other refusal.
//!
//! The child's exit status travels over `SessionStatus`, and a stop over `StopSession`, keyed by
//! the pid [`SpawnRelayed`](crate::request::SpawnRelayedRequest) returns. A caller that drops the
//! connection ends the child too: a full disconnect is a stop request, so a daemon that
//! goes away does not leave an agent running as somebody else's user. A caller that only
//! half-closes stdin (`SHUT_WR`) gives the child EOF instead and keeps its run.

use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::unix::pipe;
use tokio::net::UnixStream;

use crate::error::SupervisorError;
use crate::spawn_broker::fork_broker::ChildStdio;
use crate::supervisor::Supervisor;

/// Largest chunk of the child's stderr logged as one line.
const STDERR_CHUNK: usize = 16 * 1024;

/// Connect to the caller's relay socket, having checked that the socket is the caller's.
///
/// Both refusals are [`SupervisorError::Denied`]; what actually went wrong is logged.
pub async fn connect_to_callers_socket_on(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    caller_uid: u32,
) -> Result<UnixStream, SupervisorError> {
    crate::policy::plain_absolute_path(path)?;
    // `metadata`, as before: the question stays about the name itself.
    let metadata = fs.metadata(path).map_err(|e| {
        log::warn!(target: "tddy_supervisor::relay", "relay socket {} unusable: {e}", path.display());
        SupervisorError::Denied
    })?;
    if metadata.kind != tddy_fs_contract::FsKind::Socket || metadata.uid != Some(caller_uid) {
        log::warn!(
            target: "tddy_supervisor::relay",
            "relay socket {} is not a socket owned by uid {caller_uid}",
            path.display()
        );
        return Err(SupervisorError::Denied);
    }
    let stream = UnixStream::connect(path).await.map_err(|e| {
        log::warn!(target: "tddy_supervisor::relay", "cannot connect to {}: {e}", path.display());
        SupervisorError::Denied
    })?;
    match stream.peer_cred() {
        Ok(peer) if peer.uid() == caller_uid => Ok(stream),
        other => {
            log::warn!(
                target: "tddy_supervisor::relay",
                "the listener at {} is not uid {caller_uid}: {other:?}",
                path.display()
            );
            Err(SupervisorError::Denied)
        }
    }
}

/// Carry bytes between `stream` and the child's stdio until the child's output ends.
///
/// `stderr` is logged, never relayed: the protocol rides stdout. A caller that drops the whole
/// connection stops the session through `supervisor`, with `grace` before `SIGKILL` — the same
/// grace `StopSession` gives it, since how long a process gets to exit is a property of the host,
/// not of who asked. A caller that only half-closes stdin (`SHUT_WR`) just gives the child EOF.
pub fn relay(
    supervisor: Arc<Supervisor>,
    pid: u32,
    stream: UnixStream,
    stdio: ChildStdio,
    grace: Duration,
) {
    relay_with_stderr(supervisor, pid, stream, None, stdio, grace);
}

/// [`relay`] with an optional separate `stderr_stream` for the child's stderr.
///
/// When `stderr_stream` is `Some`, stderr is copied to that socket until EOF instead of logged;
/// caller stdin half-close (`SHUT_WR`) closes child stdin without stopping the child while a full
/// disconnect still stops it.
pub fn relay_with_stderr(
    supervisor: Arc<Supervisor>,
    pid: u32,
    stream: UnixStream,
    stderr_stream: Option<UnixStream>,
    stdio: ChildStdio,
    grace: Duration,
) {
    let stopper = Arc::clone(&supervisor);
    if pump_with_stderr(pid, stream, stderr_stream, stdio, move || {
        stop(&stopper, pid, grace)
    })
    .is_err()
    {
        log::error!(target: "tddy_supervisor::relay", "session {pid}: its pipes cannot be driven");
        stop(&supervisor, pid, grace);
    }
}

/// The byte-moving half of [`relay`], with what to do when the caller goes away passed in.
///
/// `Err` when a pipe cannot be driven asynchronously; nothing was started then.
pub fn pump(
    pid: u32,
    stream: UnixStream,
    stdio: ChildStdio,
    on_caller_gone: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    pump_with_stderr(pid, stream, None, stdio, on_caller_gone)
}

/// [`pump`] carrying an optional separate `stderr_stream` and distinguishing caller stdin
/// half-close (`SHUT_WR`) from full peer disconnect.
pub fn pump_with_stderr(
    pid: u32,
    stream: UnixStream,
    stderr_stream: Option<UnixStream>,
    stdio: ChildStdio,
    on_caller_gone: impl FnOnce() + Send + 'static,
) -> std::io::Result<()> {
    let ChildStdio {
        stdin,
        stdout,
        stderr,
    } = stdio;
    let (mut stdin, mut stdout, mut stderr) = (
        pipe_sender(stdin)?,
        pipe_receiver(stdout)?,
        pipe_receiver(stderr)?,
    );
    // The watcher polls a descriptor of its own, a duplicate of the stream's: the relay tasks
    // close theirs whenever they end (or the runtime drops them), and a watcher polling a closed
    // descriptor number would read `POLLNVAL` forever, or another socket's state once the number
    // is reused.
    let watch_fd = stream.as_fd().try_clone_to_owned()?;
    let (mut from_caller, mut to_caller) = stream.into_split();

    // Fired at most once, from whichever task first sees the peer fully gone: a failed write to
    // it, or a `POLLHUP`/`POLLERR` on it. Caller stdin half-close (`SHUT_WR`) reads as EOF here
    // too but leaves the peer half open, so it only closes the child's stdin — never this.
    let fired = Arc::new(AtomicBool::new(false));
    let stdout_done = Arc::new(AtomicBool::new(false));
    let callback: GoneCallback = Arc::new(Mutex::new(Some(Box::new(on_caller_gone))));

    tokio::spawn(async move {
        // The caller's end of input, or an error either side — which includes a child that
        // stopped reading its stdin. Either way the child gets EOF on its stdin, and a caller
        // that only half-closed is still owed the child's whole stdout.
        let _ = tokio::io::copy(&mut from_caller, &mut stdin).await;
        drop(stdin);
        drop(from_caller);
    });
    {
        let (fired, callback) = (Arc::clone(&fired), Arc::clone(&callback));
        // Raised when the task ends however it ends — finished, or dropped with its runtime, even
        // before it was first polled; built here so the task owns it from the moment it exists.
        let stdout_done = RaisedOnDrop(Arc::clone(&stdout_done));
        tokio::spawn(async move {
            let copied = tokio::io::copy(&mut stdout, &mut to_caller).await;
            drop(stdout_done);
            match copied {
                Ok(_) => {
                    let _ = to_caller.shutdown().await;
                }
                // The peer's read half is gone: a full disconnect, not a half-close.
                Err(_) => fire_gone(&fired, &callback),
            }
        });
    }
    match stderr_stream {
        Some(mut err_stream) => {
            tokio::spawn(async move {
                let _ = tokio::io::copy(&mut stderr, &mut err_stream).await;
                let _ = err_stream.shutdown().await;
            });
        }
        None => {
            tokio::spawn(log_stderr(pid, stderr));
        }
    }
    watch_peer_for_hangup(watch_fd, fired, callback, stdout_done);
    Ok(())
}

/// Raises its flag when dropped, so a flag that says "this task is over" is raised on every way out
/// of the task, including its cancellation.
struct RaisedOnDrop(Arc<AtomicBool>);

impl Drop for RaisedOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// What to do when the caller is fully gone, at most once: `stop` in [`relay`], the test's flag
/// under test.
type GoneCallback = Arc<Mutex<Option<Box<dyn FnOnce() + Send + 'static>>>>;

fn fire_gone(fired: &Arc<AtomicBool>, callback: &GoneCallback) {
    if fired.swap(true, Ordering::SeqCst) {
        return;
    }
    let taken = callback.lock().expect("caller-gone callback").take();
    if let Some(call) = taken {
        call();
    }
}

/// Report the caller as gone when its socket fully disconnects (`POLLHUP`/`POLLERR`), while the
/// child's stdout is still flowing.
///
/// A caller that only half-closed stdin (`SHUT_WR`) reads as EOF on the relay stream but never
/// raises hangup, so this watcher stays silent for it — the stdin task above already gave the
/// child EOF, and the child is still owed its run. `poll` reports hangup level-triggered, so the
/// first poll after a full disconnect fires even when the child's stdout already ended.
fn watch_peer_for_hangup(
    fd: OwnedFd,
    fired: Arc<AtomicBool>,
    callback: GoneCallback,
    stdout_done: Arc<AtomicBool>,
) {
    tokio::task::spawn_blocking(move || {
        // `POLLRDHUP` must be requested for `revents` to carry it, while `POLLHUP`/`POLLERR`
        // always arrive; the events mask matters beyond what is reported. A peer that only
        // half-closed stdin (`SHUT_WR`) reports `POLLIN`|`POLLRDHUP` with no `POLLHUP`, and a
        // fully disconnected peer reports `POLLHUP` — so hangup is `POLLHUP` (or `POLLERR`) and
        // nothing else.
        #[cfg(target_os = "linux")]
        let events = libc::POLLIN | libc::POLLHUP | libc::POLLERR | libc::POLLRDHUP;
        #[cfg(not(target_os = "linux"))]
        let events = libc::POLLIN | libc::POLLHUP | libc::POLLERR;
        let mut watched = libc::pollfd {
            fd: fd.as_raw_fd(),
            events: events as _,
            revents: 0,
        };
        loop {
            watched.revents = 0;
            // SAFETY: `watched` is a live single entry that `poll` only writes `revents` into,
            // and `fd` is this watcher's own descriptor, open until it returns.
            let ready = unsafe { libc::poll(&mut watched as *mut libc::pollfd, 1, 50) };
            if ready < 0 {
                if std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) {
                    continue;
                }
                return;
            }
            // Defence in depth: a descriptor `poll` calls invalid is not a hangup to report, and
            // polling it again can never change that.
            if ready > 0 && (watched.revents & libc::POLLNVAL) != 0 {
                return;
            }
            if ready > 0 && (watched.revents & (libc::POLLHUP | libc::POLLERR)) != 0 {
                fire_gone(&fired, &callback);
                return;
            }
            // Checked after the poll, never before: a hangup that came first is reported even when
            // the child's stdout has already ended. `stdout_done` is raised however the stdout task
            // ends, its cancellation with the runtime included, so this loop cannot outlive it.
            if stdout_done.load(Ordering::SeqCst) || fired.load(Ordering::SeqCst) {
                return;
            }
        }
    });
}

/// Log the child's stderr, chunk by chunk, until it ends.
async fn log_stderr(pid: u32, mut stderr: pipe::Receiver) {
    let mut buffer = vec![0u8; STDERR_CHUNK];
    loop {
        match stderr.read(&mut buffer).await {
            Ok(0) | Err(_) => return,
            Ok(n) => log::debug!(
                target: "tddy_supervisor::relay",
                "session {pid} stderr: {}",
                String::from_utf8_lossy(&buffer[..n]).trim_end()
            ),
        }
    }
}

fn stop(supervisor: &Arc<Supervisor>, pid: u32, grace: Duration) {
    if let Err(e) = supervisor.stop_session(pid, grace) {
        log::debug!(target: "tddy_supervisor::relay", "session {pid} stop: {e}");
    }
}

fn pipe_sender(stdin: std::process::ChildStdin) -> std::io::Result<pipe::Sender> {
    // A pipe end is an fd, not a file: tokio's pipe takes the owned fd as the file it wraps,
    // with the target type inferred rather than named.
    pipe::Sender::from_file(OwnedFd::from(stdin).into())
}

fn pipe_receiver<T: Into<OwnedFd>>(end: T) -> std::io::Result<pipe::Receiver> {
    pipe::Receiver::from_file(end.into().into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};

    fn this_uid() -> u32 {
        unsafe { libc::geteuid() }
    }

    fn a_socket_dir() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    #[tokio::test]
    async fn connects_to_a_socket_the_caller_owns() {
        // Given a socket the caller is listening on
        let dir = a_socket_dir();
        let path = dir.path().join("relay.sock");
        let _listener = tokio::net::UnixListener::bind(&path).expect("bind");

        // When
        let stream =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid()).await;

        // Then
        assert!(stream.is_ok());
    }

    #[tokio::test]
    async fn refuses_a_socket_owned_by_somebody_else() {
        // Given a socket owned by this uid
        let dir = a_socket_dir();
        let path = dir.path().join("relay.sock");
        let _listener = tokio::net::UnixListener::bind(&path).expect("bind");

        // When a caller with another uid names it
        let refusal =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid() + 1).await;

        // Then
        assert_eq!(refusal.err(), Some(SupervisorError::Denied));
    }

    #[tokio::test]
    async fn refuses_a_path_that_is_not_a_socket() {
        // Given a plain file the caller owns
        let dir = a_socket_dir();
        let path = dir.path().join("plain-file");
        std::fs::write(&path, b"x").expect("write");

        // When
        let refusal =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid()).await;

        // Then
        assert_eq!(refusal.err(), Some(SupervisorError::Denied));
    }

    #[tokio::test]
    async fn refuses_a_symlink_to_a_socket_rather_than_following_it() {
        // Given a symlink to a socket the caller owns
        let dir = a_socket_dir();
        let path = dir.path().join("relay.sock");
        let _listener = tokio::net::UnixListener::bind(&path).expect("bind");
        let link = dir.path().join("link.sock");
        std::os::unix::fs::symlink(&path, &link).expect("symlink");

        // When the caller names the link
        let refusal =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &link, this_uid()).await;

        // Then
        assert_eq!(refusal.err(), Some(SupervisorError::Denied));
    }

    #[tokio::test]
    async fn refuses_a_relative_socket_path() {
        // Given / When
        let refusal = connect_to_callers_socket_on(
            &tddy_fs_testing::DiskFs,
            Path::new("relay.sock"),
            this_uid(),
        )
        .await;

        // Then
        assert_eq!(refusal.err(), Some(SupervisorError::Denied));
    }

    #[tokio::test]
    async fn refuses_a_socket_path_with_parent_components() {
        // Given / When
        let refusal = connect_to_callers_socket_on(
            &tddy_fs_testing::DiskFs,
            Path::new("/tmp/../relay.sock"),
            this_uid(),
        )
        .await;

        // Then
        assert_eq!(refusal.err(), Some(SupervisorError::Denied));
    }

    fn a_cat() -> (std::process::Child, ChildStdio) {
        let mut child = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn cat");
        let stdio = ChildStdio {
            stdin: child.stdin.take().expect("stdin"),
            stdout: child.stdout.take().expect("stdout"),
            stderr: child.stderr.take().expect("stderr"),
        };
        (child, stdio)
    }

    #[tokio::test]
    async fn relays_bytes_both_ways_between_the_socket_and_the_child() {
        // Given a caller connected to a relay pumping a `cat`
        let dir = a_socket_dir();
        let path = dir.path().join("relay.sock");
        let listener = tokio::net::UnixListener::bind(&path).expect("bind");
        let supervisor_side =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid())
                .await
                .expect("connect");
        let (mut caller, _) = listener.accept().await.expect("accept");
        let (mut child, stdio) = a_cat();
        pump(1, supervisor_side, stdio, || {}).expect("pump");

        // When the caller writes and reads back
        caller.write_all(b"hello agent\n").await.expect("write");
        let mut echoed = [0u8; 12];
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            caller.read_exact(&mut echoed),
        )
        .await
        .expect("the echo arrived")
        .expect("read");

        // Then the child's echo came back over the socket
        assert_eq!(&echoed, b"hello agent\n");
        let _ = child.kill();
        let _ = child.wait();
    }

    /// A runtime that ends before the hangup watcher ever ran must not wait for it forever.
    ///
    /// Under load the watcher (a blocking task) can start only after the runtime has dropped the
    /// relay tasks and with them the socket it was told to watch. Polling that closed descriptor
    /// reports `POLLNVAL`, which is neither hangup nor error, so an unguarded watcher never
    /// returned — and the runtime's drop waits for every blocking task.
    #[test]
    fn a_runtime_that_ends_before_the_hangup_watcher_starts_does_not_wait_for_it() {
        // Given a runtime whose only blocking thread is taken, so the watcher queues behind it
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(1)
            .build()
            .expect("runtime");
        let (release, held) = std::sync::mpsc::channel::<()>();
        let (taken_sender, taken) = std::sync::mpsc::channel::<()>();
        runtime.spawn_blocking(move || {
            taken_sender.send(()).expect("report the thread taken");
            let _ = held.recv();
        });
        taken.recv().expect("the blocking thread is taken");

        // And a relay pumping a `cat` for a caller that stays connected
        let dir = a_socket_dir();
        let (caller, mut child) = runtime.block_on(async {
            let path = dir.path().join("relay.sock");
            let listener = tokio::net::UnixListener::bind(&path).expect("bind");
            let supervisor_side =
                connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid())
                    .await
                    .expect("connect");
            let (caller, _) = listener.accept().await.expect("accept");
            let (child, stdio) = a_cat();
            pump(1, supervisor_side, stdio, || {}).expect("pump");
            (caller.into_std().expect("a std stream"), child)
        });

        // When the runtime ends and only then the blocking thread is freed
        let (ended_sender, ended) = std::sync::mpsc::channel::<()>();
        let ending = std::thread::spawn(move || {
            drop(runtime);
            let _ = ended_sender.send(());
        });
        release.send(()).expect("free the blocking thread");

        // Then the runtime ended without the watcher holding it
        let result = ended.recv_timeout(std::time::Duration::from_secs(10));
        let _ = child.kill();
        let _ = child.wait();
        drop(caller);
        assert!(
            result.is_ok(),
            "the runtime was still waiting for the hangup watcher after its relay was gone"
        );
        ending.join().expect("the ending thread");
    }

    #[tokio::test]
    async fn a_caller_that_hangs_up_is_reported_so_the_child_can_be_stopped() {
        // Given a caller connected to a relay that records when the caller goes away
        let dir = a_socket_dir();
        let path = dir.path().join("relay.sock");
        let listener = tokio::net::UnixListener::bind(&path).expect("bind");
        let supervisor_side =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid())
                .await
                .expect("connect");
        let (caller, _) = listener.accept().await.expect("accept");
        let (mut child, stdio) = a_cat();
        let gone = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&gone);
        pump(1, supervisor_side, stdio, move || {
            flag.store(true, Ordering::SeqCst)
        })
        .expect("pump");

        // When the caller hangs up
        drop(caller);

        // Then the relay reports it within the deadline
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !gone.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(gone.load(Ordering::SeqCst));
        let _ = child.kill();
        let _ = child.wait();
    }

    #[tokio::test]
    #[cfg_attr(
        target_os = "macos",
        ignore = "macOS reports a half-closed socket as the caller gone"
    )]
    async fn half_closing_stdin_delivers_eof_and_lets_child_finish_without_reporting_caller_gone() {
        // Given a caller connected to a relay pumping `cat` (which exits cleanly once stdin reaches EOF)
        let dir = a_socket_dir();
        let path = dir.path().join("relay-halfclose.sock");
        let listener = tokio::net::UnixListener::bind(&path).expect("bind");
        let supervisor_side =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &path, this_uid())
                .await
                .expect("connect");
        let (caller, _) = listener.accept().await.expect("accept");
        let (mut child, stdio) = a_cat();
        let gone = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&gone);
        pump_with_stderr(1, supervisor_side, None, stdio, move || {
            flag.store(true, Ordering::SeqCst);
        })
        .expect("pump");

        // When the caller writes stdin, shuts down its write half (`SHUT_WR`), and drains stdout
        let (mut reader, mut writer) = caller.into_split();
        writer.write_all(b"done\n").await.expect("write");
        writer.shutdown().await.expect("shutdown write half");
        let mut output = Vec::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            reader.read_to_end(&mut output),
        )
        .await
        .expect("stdout drains cleanly")
        .expect("read stdout");

        // Then all stdout arrived and `on_caller_gone` was never triggered
        assert_eq!(&output, b"done\n");
        assert!(
            !gone.load(Ordering::SeqCst),
            "half-closing stdin must not report the caller as gone"
        );
        let status = child.wait().expect("wait cat");
        assert!(status.success());
    }

    #[tokio::test]
    async fn pump_with_stderr_relays_child_stderr_to_the_stderr_socket() {
        // Given a child that writes to both stdout and stderr, wired to separate caller sockets
        let dir = a_socket_dir();
        let relay_path = dir.path().join("relay.sock");
        let stderr_path = dir.path().join("stderr.sock");
        let relay_listener = tokio::net::UnixListener::bind(&relay_path).expect("bind relay");
        let stderr_listener = tokio::net::UnixListener::bind(&stderr_path).expect("bind stderr");
        let supervisor_relay =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &relay_path, this_uid())
                .await
                .expect("connect relay");
        let supervisor_stderr =
            connect_to_callers_socket_on(&tddy_fs_testing::DiskFs, &stderr_path, this_uid())
                .await
                .expect("connect stderr");
        let (mut caller_relay, _) = relay_listener.accept().await.expect("accept relay");
        let (mut caller_stderr, _) = stderr_listener.accept().await.expect("accept stderr");
        let mut child = Command::new("/bin/sh")
            .args(["-c", "printf 'out-bytes'; printf 'err-bytes' >&2"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn sh");
        let stdio = ChildStdio {
            stdin: child.stdin.take().expect("stdin"),
            stdout: child.stdout.take().expect("stdout"),
            stderr: child.stderr.take().expect("stderr"),
        };

        // When pumped with `Some(supervisor_stderr)`
        pump_with_stderr(1, supervisor_relay, Some(supervisor_stderr), stdio, || {})
            .expect("pump_with_stderr");
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let (stdout_res, stderr_res) =
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                tokio::join!(
                    caller_relay.read_to_end(&mut stdout),
                    caller_stderr.read_to_end(&mut stderr),
                )
            })
            .await
            .expect("streams finish");
        stdout_res.expect("read stdout");
        stderr_res.expect("read stderr");

        // Then stdout and stderr arrive on their respective sockets
        assert_eq!(String::from_utf8_lossy(&stdout), "out-bytes");
        assert_eq!(String::from_utf8_lossy(&stderr), "err-bytes");
        let _ = child.wait();
    }
}
