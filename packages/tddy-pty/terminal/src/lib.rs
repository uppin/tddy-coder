//! The pure and stateless pieces of a PTY's input side: the in-band resize codec and the writer a
//! terminal's stdin is pumped through.

pub mod resize;
pub mod terminal_writer;

pub use resize::strip_resize;
pub use terminal_writer::terminal_writer;
