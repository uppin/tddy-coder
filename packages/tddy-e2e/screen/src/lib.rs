//! The client half of a terminal: the screen its output draws, and the bytes its input sends.

pub mod input_encoding;
pub mod screen_parser;

pub use input_encoding::{encode_resize, event_to_bytes};
pub use screen_parser::ScreenParser;
