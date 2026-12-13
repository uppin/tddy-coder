//! Forward paging over a retained window of output.
//!
//! The live [`super::TerminalCapture`] and its on-disk [`crate::CaptureRecording`] hold the same
//! window, so they page it with this one function: a stopped session's history answers the same
//! chunks, with the same offsets, as the live terminal did.

use std::collections::VecDeque;

use super::{CaptureChunk, EscapeParser};

/// Up to `max_bytes` from `from_offset` forward, bounded above by `until_offset` (0 = the window's
/// end), over `window` — the bytes at absolute offsets `window_start..window_end`.
///
/// `from_offset` is clamped up to `window_start` when older bytes are no longer retained.
pub(crate) fn forward_chunk(
    window: &[u8],
    window_start: u64,
    window_end: u64,
    from_offset: u64,
    until_offset: u64,
    max_bytes: usize,
) -> CaptureChunk {
    let chunk_start = from_offset.max(window_start);
    let cap = if until_offset == 0 {
        window_end
    } else {
        until_offset.min(window_end)
    };
    // Nothing to return once the fill has reached the upper bound.
    if chunk_start >= cap {
        return CaptureChunk {
            data: Vec::new(),
            start_offset: chunk_start,
            end_offset: chunk_start,
            at_oldest: chunk_start == window_start,
            at_end: true,
        };
    }
    let chunk_end = (chunk_start.saturating_add(max_bytes as u64)).min(cap);
    let buffer_start = (chunk_start - window_start) as usize;
    let buffer_end = (chunk_end - window_start) as usize;
    CaptureChunk {
        data: window[buffer_start..buffer_end].to_vec(),
        start_offset: chunk_start,
        end_offset: chunk_end,
        at_oldest: chunk_start == window_start,
        at_end: chunk_end >= cap,
    }
}

/// The absolute offset at which the last `max_lines` lines of `window` begin — the window a paged
/// forward fill transfers. `window` holds the bytes at absolute offsets `window_start..`; a ring
/// holding fewer than `max_lines` lines, or `max_lines = 0`, gives `window_start`.
///
/// A line starts after a newline the stream parser saw between escape sequences: a newline inside
/// a sequence's payload is that payload's byte, not a line break, so the answer never lands inside
/// an escape sequence. One bounded pass over the window; only the last `max_lines` line starts are
/// kept.
pub(crate) fn window_start_offset(window: &[u8], window_start: u64, max_lines: u32) -> u64 {
    let max_lines = max_lines as usize;
    if max_lines == 0 {
        return window_start;
    }
    let mut parser = EscapeParser::new();
    let mut last_line_starts = VecDeque::with_capacity(max_lines.min(window.len()));
    for (index, byte) in window.iter().enumerate() {
        let between_sequences = parser.at_sequence_boundary();
        let _ = parser.feed(*byte);
        let starts_a_line = *byte == b'\n' && between_sequences && index + 1 < window.len();
        if starts_a_line {
            last_line_starts.push_back(index + 1);
            if last_line_starts.len() > max_lines {
                last_line_starts.pop_front();
            }
        }
    }
    if last_line_starts.len() == max_lines {
        window_start + last_line_starts[0] as u64
    } else {
        window_start
    }
}
