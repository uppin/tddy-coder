//! A ratatui backend for a terminal that is somewhere else: its bytes are captured and sent to a client.
//!
//! [`CrosstermBackend`] asks the terminal of its own process for the size and the cursor position. A virtual terminal has
//! no such terminal, or has another one: `Terminal::clear` and `Terminal::resize` then fail before they reset the buffer
//! the next frame is compared with, and that frame leaves out all that did not change. This backend answers both itself.

use std::io::{self, Write};

use ratatui::backend::{Backend, ClearType, CrosstermBackend, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};

use crate::capturing_writer::CapturingWriter;

pub struct HeadlessBackend {
    inner: CrosstermBackend<CapturingWriter>,
    size: Size,
    cursor: Position,
}

impl HeadlessBackend {
    pub fn new(writer: CapturingWriter, size: Size) -> Self {
        Self {
            inner: CrosstermBackend::new(writer),
            size,
            cursor: Position::ORIGIN,
        }
    }

    /// Takes over the size the client's terminal has now.
    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }
}

impl Backend for HeadlessBackend {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        self.inner.draw(content)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    /// Where the cursor was last put. Drawing moves it too, and every frame puts it back in its place.
    fn get_cursor_position(&mut self) -> io::Result<Position> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.cursor = position.into();
        self.inner.set_cursor_position(self.cursor)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        Ok(self.size)
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        Ok(WindowSize {
            columns_rows: self.size,
            pixels: Size::ZERO,
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.inner)
    }
}

/// For the sequences that are no part of a frame, such as the one that enables mouse tracking.
impl Write for HeadlessBackend {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Write::flush(&mut self.inner)
    }
}
