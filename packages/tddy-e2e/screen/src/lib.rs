//! The client half of a terminal: the screen its output draws, and the bytes its input sends.

pub mod input_encoding;
pub mod screen_parser;

pub use input_encoding::{encode_resize, event_to_bytes};
pub use screen_parser::{
    assert_segmented_echo, compact_screen, compact_screen_for_echo_assertions,
    eventually_segmented_echo, longest_echo_prefix_len_in_compact, longest_echo_prefix_raw_compact,
    segmented_echo_complete, ScreenParser, SegmentedEchoFailureStyle, SegmentedEchoWaitParams,
};
