//! What a language server last wrote to stderr, kept for whoever is told that it has gone.

use std::collections::VecDeque;

/// How many of the server's last lines are kept.
const LAST_LINES: usize = 20;

/// How many bytes of one line are kept. rust-analyzer logs whole protocol messages, and one that
/// carries a Bazel workspace's description is ten megabytes: quoted in full, it hides what went wrong.
const LINE_LENGTH: usize = 500;

/// The end of a server's stderr, and where it panicked if it did.
///
/// A Rust panic is written first and its backtrace after it, so the end of the output alone would
/// report a stack of frames and not what went wrong.
#[derive(Debug, Default)]
pub(crate) struct StderrTail {
    last: VecDeque<String>,
    /// The first panic's line and the one after it, which is its message.
    panicked: Vec<String>,
    /// Output since the last newline.
    unfinished: QuotedLine,
}

/// The start of one line, and how much of it was left out.
#[derive(Debug, Default)]
struct QuotedLine {
    start: String,
    left_out: usize,
}

impl QuotedLine {
    fn push(&mut self, piece: &str) {
        let room = match self.left_out {
            0 => LINE_LENGTH - self.start.len(),
            _ => 0,
        };
        let kept = piece.floor_char_boundary(room);
        self.start.push_str(&piece[..kept]);
        self.left_out += piece.len() - kept;
    }

    /// The line as it is quoted, leaving this one empty for the next.
    fn take(&mut self) -> String {
        let Self { start, left_out } = std::mem::take(self);
        match left_out {
            0 => start.trim_end().to_string(),
            _ => format!("{start} [... {left_out} more bytes]"),
        }
    }
}

/// `line` as it is quoted in a refusal: its start, when it is long.
pub(crate) fn quoted(line: &str) -> String {
    let mut quoted = QuotedLine::default();
    quoted.push(line);
    quoted.take()
}

impl StderrTail {
    /// Take in `chunk`, which may end in the middle of a line.
    pub(crate) fn push(&mut self, chunk: &str) {
        let mut rest = chunk;
        while let Some((line, after)) = rest.split_once('\n') {
            self.unfinished.push(line);
            let line = self.unfinished.take();
            self.keep(line);
            rest = after;
        }
        self.unfinished.push(rest);
    }

    fn keep(&mut self, line: String) {
        let in_the_panic = match self.panicked.len() {
            0 => line.contains("panicked at"),
            1 => true,
            _ => false,
        };
        if in_the_panic {
            self.panicked.push(line.clone());
        }
        if self.last.len() == LAST_LINES {
            self.last.pop_front();
        }
        self.last.push_back(line);
    }

    /// One account of what was written, to follow how the server ended.
    pub(crate) fn account(&mut self) -> String {
        if !self.unfinished.start.is_empty() {
            let line = self.unfinished.take();
            self.keep(line);
        }
        if self.last.is_empty() {
            return "it wrote nothing to stderr".to_string();
        }
        let tail = Vec::from_iter(self.last.iter().cloned()).join("\n");
        match self.panicked.first() {
            Some(first) if !self.last.contains(first) => format!(
                "it wrote to stderr:\n{}\n[...]\n{tail}",
                self.panicked.join("\n")
            ),
            _ => format!("it wrote to stderr:\n{tail}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_panics_message_that_its_backtrace_pushed_out_of_the_last_lines() {
        // Given a server that panicked and then wrote a long backtrace, in chunks that split lines
        let mut stderr = StderrTail::default();
        stderr.push("thread 'LspServer' panicked at base-db/src/lib.rs:175:21:\nno source ");
        stderr.push("root\nstack backtrace:\n");
        for frame in 0..40 {
            stderr.push(&format!("  {frame}: a_frame\n"));
        }

        // When it is asked for an account
        let account = stderr.account();

        // Then both the panic and the end of the backtrace are in it
        assert!(
            account.contains("panicked at base-db/src/lib.rs:175:21:\nno source root\n[...]")
                && account.ends_with("39: a_frame"),
            "{account}"
        );
    }

    #[test]
    fn quotes_the_start_of_a_line_too_long_to_read_and_says_how_much_it_left_out() {
        // Given a server that logged a message of megabytes, in chunks, before it said what went wrong
        let mut stderr = StderrTail::default();
        stderr.push("WARN overly long loop turn: ");
        for _ in 0..1000 {
            stderr.push(&"é".repeat(1000));
        }
        stderr.push("\nerror: no such crate\n");

        // When it is asked for an account
        let account = stderr.account();

        // Then the long line is cut, and what went wrong can be read after it
        assert!(
            account.starts_with("it wrote to stderr:\nWARN overly long loop turn: é")
                && account.ends_with("[... 1999528 more bytes]\nerror: no such crate")
                && account.len() < 2 * LINE_LENGTH,
            "{} bytes: {}",
            account.len(),
            quoted(&account)
        );
    }
}
