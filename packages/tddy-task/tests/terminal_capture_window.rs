//! Acceptance tests: `TerminalCapture::window_start_offset` answers where the last N lines of
//! retained output begin, so a paged forward fill transfers only the window the client's page
//! scrollback keeps.
//!
//! Changeset: docs/dev/1-WIP/2026-12-13-term-scroll-paged-history-fill.md

use tddy_task::TerminalCapture;

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

struct TerminalCaptureBuilder {
    writes: Vec<Vec<u8>>,
}

fn a_terminal_capture() -> TerminalCaptureBuilder {
    TerminalCaptureBuilder { writes: Vec::new() }
}

impl TerminalCaptureBuilder {
    fn with_output(mut self, text: &str) -> Self {
        self.writes.push(text.as_bytes().to_vec());
        self
    }

    fn build(self) -> TerminalCapture {
        let mut capture = TerminalCapture::new();
        for write in &self.writes {
            capture.append(write);
        }
        capture
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn window_start_offset_is_the_first_byte_of_the_last_window_lines() {
    // Given a capture holding four seven-byte lines
    let capture = a_terminal_capture()
        .with_output("line-0\nline-1\nline-2\nline-3\n")
        .build();

    // When the window is the last two lines
    let start = capture.window_start_offset(2);

    // Then it begins at the third line's first byte
    assert_eq!(start, 14);
}

#[test]
fn window_wider_than_the_retained_lines_starts_at_the_rings_oldest_byte() {
    // Given a capture holding two lines
    let capture = a_terminal_capture().with_output("only-0\nonly-1\n").build();

    // When the window is far wider than what is retained
    let start = capture.window_start_offset(50_000);

    // Then the whole retained capture is the window
    assert_eq!(start, capture.start_offset());
    assert_eq!(start, 0);
}

#[test]
fn window_start_offset_never_splits_an_escape_sequence() {
    // Given a capture whose second line opens with an SGR colour sequence
    let capture = a_terminal_capture()
        .with_output("plain\n\x1b[31mred-line\nlast\n")
        .build();

    // When the window is the last two lines
    let start = capture.window_start_offset(2);

    // Then it begins at the escape sequence's first byte (offset 6, after "plain\n"), not
    // inside the sequence
    assert_eq!(start, 6);
}
