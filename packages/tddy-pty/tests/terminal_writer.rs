//! Acceptance: a terminal receives what tddy writes to it and nothing else, also when the writer
//! goes away while something still reads the terminal.

#![cfg(unix)]

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;

use portable_pty::{native_pty_system, MasterPty, PtyPair, PtySize};
use tddy_pty::terminal_writer;

/// A terminal somebody else reads key by key, as a tmux server reads its client's.
struct ATerminalReadKeyByKey {
    pty: PtyPair,
    reader: File,
}

fn a_terminal_read_key_by_key() -> ATerminalReadKeyByKey {
    let pty = native_pty_system()
        .openpty(PtySize::default())
        .expect("a terminal opens");
    let device = pty.master.tty_name().expect("the terminal has a device");
    let reader = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOCTTY)
        .open(device)
        .expect("the terminal's device opens");
    // SAFETY: `termios` is plain data that `tcgetattr` fills in, and the descriptor is open.
    unsafe {
        let mut mode: libc::termios = std::mem::zeroed();
        assert_eq!(libc::tcgetattr(reader.as_raw_fd(), &mut mode), 0);
        libc::cfmakeraw(&mut mode);
        assert_eq!(
            libc::tcsetattr(reader.as_raw_fd(), libc::TCSANOW, &mode),
            0
        );
    }
    ATerminalReadKeyByKey { pty, reader }
}

impl ATerminalReadKeyByKey {
    fn master(&self) -> &dyn MasterPty {
        self.pty.master.as_ref()
    }

    /// Every key the terminal received, up to and including `last`.
    fn keys_up_to(&mut self, last: u8) -> Vec<u8> {
        let mut keys = Vec::new();
        while keys.last() != Some(&last) {
            let mut key = [0u8; 1];
            self.reader.read_exact(&mut key).expect("a key is read");
            keys.push(key[0]);
        }
        keys
    }

    /// A person types `key` on the terminal, past any writer of tddy's.
    fn a_person_types(&self, key: u8) {
        let master = self.master().as_raw_fd().expect("the master is open");
        // SAFETY: writes one byte from a live buffer to an open descriptor.
        let written = unsafe { libc::write(master, [key].as_ptr().cast(), 1) };
        assert_eq!(written, 1);
    }
}

#[test]
fn a_dropped_writer_types_nothing_into_the_terminal() {
    // Given a terminal something else keeps reading, and a line half typed through tddy's writer
    let mut terminal = a_terminal_read_key_by_key();
    let mut writer = terminal_writer(terminal.master()).expect("the terminal has a writer");
    writer.write_all(b"rm").expect("the keys are written");

    // When the writer goes away, and a person types on
    drop(writer);
    terminal.a_person_types(b'!');

    // Then the terminal received only what was typed: no newline and no end of file in between
    assert_eq!(terminal.keys_up_to(b'!'), b"rm!".to_vec());
}
