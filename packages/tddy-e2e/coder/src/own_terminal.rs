//! The program in a terminal of its own: a pseudo-terminal whose other end the test holds.

use std::io::{Read, Write};
use std::thread;

use portable_pty::{native_pty_system, Child, CommandBuilder, PtySize};
use tokio::sync::mpsc;

use tddy_e2e_wire::terminal::{TerminalInput, TerminalOutput};

use crate::remote_stream::CHANNEL_CAPACITY;
use crate::terminal::{Terminal, COLS, ROWS};

/// Starts `command` in a new terminal.
pub(crate) fn start(command: CommandBuilder) -> (ChildInATerminal, Terminal) {
    let pty = native_pty_system()
        .openpty(PtySize {
            rows: ROWS,
            cols: COLS,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("open a pseudo-terminal");
    let child = pty
        .slave
        .spawn_command(command)
        .expect("start the program in the terminal");
    drop(pty.slave);
    let mut from_program = pty
        .master
        .try_clone_reader()
        .expect("the terminal's output");
    let mut to_program = pty.master.take_writer().expect("the terminal's input");

    let (frames, output) = mpsc::unbounded_channel();
    thread::spawn(move || {
        let mut buffer = [0; 4096];
        // The read fails when the program has ended and so closed the terminal.
        while let Ok(count @ 1..) = from_program.read(&mut buffer) {
            let frame = TerminalOutput {
                data: buffer[..count].to_vec(),
                ..Default::default()
            };
            if frames.send(Ok(frame)).is_err() {
                return;
            }
        }
    });
    let (input, mut typed) = mpsc::channel::<TerminalInput>(CHANNEL_CAPACITY);
    thread::spawn(move || {
        // Held as long as input may come: the terminal closes with it.
        let _master = pty.master;
        while let Some(message) = typed.blocking_recv() {
            if to_program.write_all(&message.data).is_err() {
                return;
            }
        }
    });
    (ChildInATerminal(child), Terminal::new(input, output))
}

/// The program started by [`start`]. Dropping it stops it.
#[derive(Debug)]
pub(crate) struct ChildInATerminal(Box<dyn Child + Send + Sync>);

impl ChildInATerminal {
    pub(crate) fn ended(&mut self) -> Option<String> {
        let status = self.0.try_wait().expect("poll the program");
        status.map(|status| status.to_string())
    }
}

impl Drop for ChildInATerminal {
    fn drop(&mut self) {
        // Neither can fail in a way that matters: the program has ended already, or it ends now.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
