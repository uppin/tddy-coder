//! The terminal `tddy-coder` was started in gets its mode back when the terminal UI is interrupted.

#![cfg(unix)]

use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use pretty_assertions::assert_eq;

/// How long the program may take to reach a state before the test gives up on it.
const GIVE_UP_AFTER: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(10);

/// Both the Ctrl+C handler and the end of the event loop restore the mode, so this fixes the outcome
/// and not which of the two did it.
#[test]
fn an_interrupted_terminal_ui_gives_the_terminal_back_as_it_was() {
    // Given
    let terminal = PseudoTerminal::open();
    let mode_before = terminal.mode();
    assert!(
        mode_before.echoes(),
        "a new terminal echoes: {mode_before:?}"
    );
    let place = tempfile::tempdir().expect("a temporary directory");
    let mut coder = terminal.start_coder(place.path());
    wait_until(&terminal, &mut coder, "taken over the terminal", |_| {
        !terminal.mode().echoes()
    });

    // When
    interrupt(&coder);
    wait_until(&terminal, &mut coder, "ended", |coder| {
        coder.0.try_wait().expect("poll tddy-coder").is_some()
    });

    // Then
    assert_eq!(terminal.mode(), mode_before);
}

/// The settings of a terminal that a program changes and must give back.
#[derive(Debug, PartialEq, Eq)]
struct TerminalMode {
    input: libc::tcflag_t,
    output: libc::tcflag_t,
    control: libc::tcflag_t,
    local: libc::tcflag_t,
    characters: [libc::cc_t; libc::NCCS],
}

impl TerminalMode {
    fn echoes(&self) -> bool {
        self.local & libc::ECHO != 0
    }
}

/// A pseudo-terminal: the program runs on `slave`, and what it draws is read from the other end.
struct PseudoTerminal {
    slave: OwnedFd,
    drawn: Arc<Mutex<Vec<u8>>>,
}

impl PseudoTerminal {
    fn open() -> Self {
        let size = libc::winsize {
            ws_row: 40,
            ws_col: 120,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let (mut master, mut slave) = (-1, -1);
        // SAFETY: both descriptors are written by the call; the size is read only.
        let opened = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &size as *const libc::winsize as *mut libc::winsize,
            )
        };
        assert_eq!(
            opened,
            0,
            "open a pseudo-terminal: {}",
            io::Error::last_os_error()
        );
        // SAFETY: the call succeeded, so both are open and owned by nobody else.
        let (mut master, slave) =
            unsafe { (File::from_raw_fd(master), OwnedFd::from_raw_fd(slave)) };
        let drawn = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&drawn);
        // A program whose terminal is not read blocks once the terminal's buffer is full.
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count @ 1..) = master.read(&mut buffer) {
                kept.lock()
                    .expect("the drawn output")
                    .extend_from_slice(&buffer[..count]);
            }
        });
        Self { slave, drawn }
    }

    /// What the program has drawn or written to the terminal so far.
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.drawn.lock().expect("the drawn output")).into_owned()
    }

    fn mode(&self) -> TerminalMode {
        // SAFETY: `termios` is plain data, filled by the call below.
        let mut termios: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: the descriptor is open for as long as `self` is.
        let read = unsafe { libc::tcgetattr(self.slave.as_raw_fd(), &mut termios) };
        assert_eq!(
            read,
            0,
            "read the terminal's mode: {}",
            io::Error::last_os_error()
        );
        TerminalMode {
            input: termios.c_iflag,
            output: termios.c_oflag,
            control: termios.c_cflag,
            local: termios.c_lflag,
            characters: termios.c_cc,
        }
    }

    /// Starts `tddy-coder` with this terminal as its own, its data and session under `place`.
    fn start_coder(&self, place: &std::path::Path) -> Coder {
        let end = || self.slave.try_clone().expect("the terminal");
        let mut command = Command::new(tddy_workspace_bins::absolute_program(env!(
            "CARGO_BIN_EXE_tddy-coder"
        )));
        command
            .args(["--agent", "stub", "--recipe", "tdd"])
            .arg("--tddy-data-dir")
            .arg(place.join("data"))
            .arg("--session-dir")
            .arg(place.join("session"))
            .current_dir(place)
            .env("HOME", place)
            // The runner names the stub git relative to where the test started.
            .env(
                tddy_workspace_bins::git_stub::GIT_BIN_ENV,
                tddy_workspace_bins::git_stub::program(),
            )
            .env("TERM", "xterm-256color")
            .stdin(end())
            .stdout(end())
            .stderr(end());
        // SAFETY: only async-signal-safe calls between fork and exec.
        unsafe {
            command.pre_exec(|| {
                // The program's controlling terminal is this one, never the one of whoever runs
                // the tests.
                if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Coder(command.spawn().expect("spawn tddy-coder"))
    }
}

/// The started program. Dropping it stops it.
struct Coder(Child);

impl Drop for Coder {
    fn drop(&mut self) {
        // Neither can fail in a way that matters: the program has ended already, or it ends now.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn interrupt(coder: &Coder) {
    let pid = libc::pid_t::try_from(coder.0.id()).expect("a process id");
    // SAFETY: the child has not been waited for, so the id is still its own.
    let sent = unsafe { libc::kill(pid, libc::SIGINT) };
    assert_eq!(sent, 0, "send SIGINT: {}", io::Error::last_os_error());
}

fn wait_until(
    terminal: &PseudoTerminal,
    coder: &mut Coder,
    what: &str,
    mut reached: impl FnMut(&mut Coder) -> bool,
) {
    let deadline = Instant::now() + GIVE_UP_AFTER;
    while !reached(coder) {
        assert!(
            Instant::now() < deadline,
            "tddy-coder has not {what} within {GIVE_UP_AFTER:?} (status {:?}):\n{}",
            coder.0.try_wait(),
            terminal.text()
        );
        thread::sleep(POLL);
    }
}
