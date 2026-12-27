//! What a language server last wrote to stderr, kept for whoever is told that it has gone.

use std::collections::VecDeque;

/// How many of the server's last lines are kept.
const LAST_LINES: usize = 20;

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
    unfinished: String,
}

impl StderrTail {
    /// Take in `chunk`, which may end in the middle of a line.
    pub(crate) fn push(&mut self, chunk: &str) {
        self.unfinished.push_str(chunk);
        while let Some(end) = self.unfinished.find('\n') {
            let line: String = self.unfinished.drain(..=end).collect();
            self.keep(line.trim_end().to_string());
        }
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
        if !self.unfinished.is_empty() {
            let line = std::mem::take(&mut self.unfinished);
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
}
