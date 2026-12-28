//! The screen a terminal shows for the ANSI bytes it was sent. Wraps [`vt100::Parser`].

use vt100::Parser;

/// Incremental VT100 parser for ANSI terminal output (same model as Ghostty / in-process VirtualTui).
pub struct ScreenParser {
    parser: Parser,
}

impl ScreenParser {
    /// Create a parser for a terminal of `rows` × `cols` with no scrollback buffer.
    pub fn new(rows: u16, cols: u16) -> Self {
        Self {
            parser: Parser::new(rows, cols, 0),
        }
    }

    /// Resizes the screen, as a terminal does: what is on it stays until the program draws over it.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.parser.set_size(rows, cols);
    }

    /// Feed raw ANSI bytes into the parser state machine.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    /// Flattened visible screen text (rows joined with newlines), as returned by vt100.
    pub fn contents(&self) -> String {
        self.parser.screen().contents()
    }

    /// Visible screen with all whitespace removed (used for large-echo substring checks).
    pub fn compact_contents(&self) -> String {
        self.contents()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    }

    /// Whether the visible screen contains `text` as a substring.
    pub fn contains(&self, text: &str) -> bool {
        self.contents().contains(text)
    }
}
