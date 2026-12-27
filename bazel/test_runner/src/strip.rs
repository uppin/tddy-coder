//! Takes libtest's own words out of what one test's process printed.
//!
//! The child runs `<program> --exact <name> --nocapture`, so its output mixes the test's own words
//! with libtest's report of the run: "running 1 test", the prefix `test <name>[ - should panic] ... `
//! (the test's first line follows it on the same line when libtest prints the prefix before the
//! test), the final "ok"/"FAILED", and the summary with its failure list. Everything the test printed
//! itself is kept, a line a line — a script looks for `SKIP:` at a line's start. The one ambiguity
//! libtest's own capture has too: a lone "ok" or "FAILED" line the test printed before its end is
//! taken for libtest's result word.

pub struct Stripper {
    name: String,
    summary: bool,
    should_panic: bool,
    unfinished: String,
}

impl Stripper {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            summary: false,
            should_panic: false,
            unfinished: String::new(),
        }
    }

    /// Whether libtest announced the test with `- should panic`.
    pub fn should_panic(&self) -> bool {
        self.should_panic
    }

    /// Takes a chunk the child wrote; the test's own complete lines are appended to `own`.
    pub fn feed(&mut self, chunk: &str, own: &mut String) {
        self.unfinished.push_str(chunk);
        while let Some(end) = self.unfinished.find('\n') {
            let line = self.unfinished[..end].to_owned();
            self.unfinished.drain(..=end);
            self.line_of(&line, own);
        }
    }

    /// Takes the last, unfinished line: the process ended before it wrote a newline.
    pub fn finish(&mut self, own: &mut String) {
        let line = std::mem::take(&mut self.unfinished);
        if !line.is_empty() {
            self.line_of(&line, own);
        }
    }

    fn line_of(&mut self, line: &str, own: &mut String) {
        // From the result on, libtest only repeats itself: the failure list and the counts.
        if self.summary {
            return;
        }
        if starts_with_running(line) || line.starts_with("test result: ") {
            return;
        }
        if let Some((after, should_panic)) = prefix_of(&self.name, line) {
            self.should_panic |= should_panic;
            if is_a_result(after) {
                self.summary = true;
            } else if !after.is_empty() {
                // The test's first line, printed on the prefix's line.
                own.push_str(after);
                own.push('\n');
            }
            return;
        }
        if line == "ok" || line == "FAILED" {
            self.summary = true;
            return;
        }
        own.push_str(line);
        own.push('\n');
    }
}

/// `running N tests`, one test or many.
fn starts_with_running(line: &str) -> bool {
    line.strip_prefix("running ")
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(count, noun)| {
            count.parse::<usize>().is_ok() && (noun == "tests" || noun == "test")
        })
}

/// The words after the `test <name>[ - should panic] ... ` prefix, and whether the prefix named a
/// `should_panic` test.
fn prefix_of<'a>(name: &str, line: &'a str) -> Option<(&'a str, bool)> {
    let rest = line.strip_prefix("test ")?.strip_prefix(name)?;
    if let Some(after) = rest.strip_prefix(" ... ") {
        return Some((after, false));
    }
    let after = rest.strip_prefix(" - should panic ... ")?;
    Some((after, true))
}

/// The words libtest puts after the prefix when the test has ended: its verdict.
fn is_a_result(after: &str) -> bool {
    after == "ok" || after == "FAILED" || after.starts_with("ignored")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripped(output: &str) -> String {
        stripped_of("fails", output)
    }

    fn stripped_of(name: &str, output: &str) -> String {
        let mut stripper = Stripper::new(name);
        let mut own = String::new();
        stripper.feed(output, &mut own);
        stripper.finish(&mut own);
        own
    }

    const PANIC: &str = "thread 'fails' (3896099) panicked at sample.rs:17:5:\nthe sum is off\n";

    #[test]
    fn keeps_what_a_passing_test_printed() {
        // Given
        let output = "\nrunning 1 test\na line on stdout\na line on stderr\ntest prints_and_passes ... ok\n\n\
                      test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";

        // When
        let own = stripped_of("prints_and_passes", output);

        // Then
        assert_eq!(own, "\na line on stdout\na line on stderr\n");
    }

    #[test]
    fn keeps_the_first_line_that_follows_the_prefix() {
        // Given
        let output = "\nrunning 1 test\ntest prints_and_passes ... a line on stdout\na line on stderr\nok\n\n\
                      test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n";

        // When
        let own = stripped_of("prints_and_passes", output);

        // Then
        assert_eq!(own, "\na line on stdout\na line on stderr\n");
    }

    #[test]
    fn keeps_a_panic_that_arrives_before_the_result_line() {
        // Given — the panic goes to stderr at once, the result line comes when the test has ended.
        let output = format!("\nrunning 1 test\n\n{PANIC}note: run with `RUST_BACKTRACE=1` to display a backtrace\n\
                              test fails ... FAILED\n\nfailures:\n\nfailures:\n    fails\n\n\
                              test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n");

        // When
        let own = stripped(&output);

        // Then
        assert_eq!(
            own,
            format!("\n\n{PANIC}note: run with `RUST_BACKTRACE=1` to display a backtrace\n")
        );
    }

    #[test]
    fn drops_the_summary_from_the_result_on() {
        // Given
        let output = "\nrunning 1 test\ntest fails ... FAILED\n\nfailures:\n\n---- fails stdout ----\nwhatever\n\n\
                      failures:\n    fails\n\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";

        // When
        let own = stripped(output);

        // Then
        assert_eq!(own, "\n");
    }

    #[test]
    fn says_whether_the_prefix_named_a_should_panic_test() {
        // Given
        let mut stripper = Stripper::new("must_panic");
        let mut own = String::new();

        // When
        stripper.feed("\nrunning 1 test\ntest must_panic - should panic ... ok\n\ntest result: ok. 1 passed\n", &mut own);

        // Then
        assert!(stripper.should_panic());
        assert_eq!(own, "\n");
    }

    #[test]
    fn takes_the_last_unfinished_line_as_it_is() {
        // When
        let own = stripped("\nrunning 1 test\npartial output without a newline");

        // Then
        assert_eq!(own, "\npartial output without a newline\n");
    }

    #[test]
    fn takes_an_unfinished_prefix_for_nothing() {
        // Given — the test aborted after libtest printed the prefix and before it wrote more.
        let mut stripper = Stripper::new("aborts");
        let mut own = String::new();

        // When
        stripper.feed("\nrunning 1 test\ntest aborts ... ", &mut own);
        stripper.finish(&mut own);

        // Then
        assert_eq!(own, "\n");
    }

    #[test]
    fn reassembles_lines_taken_apart_across_chunks() {
        // Given
        let mut stripper = Stripper::new("fails");
        let mut own = String::new();

        // When
        stripper.feed("\nrunning 1 t", &mut own);
        stripper.feed("est\nthe sum is off\n", &mut own);
        stripper.finish(&mut own);

        // Then
        assert_eq!(own, "\nthe sum is off\n");
    }

    #[test]
    fn keeps_a_lone_ok_that_the_test_printed_before_its_end() {
        // Given — only a lone "ok" before the summary is libtest's result word; one with words on
        // the line is the test's own.
        let output = "\nrunning 1 test\nok from the test itself\ntest passes ... ok\n\ntest result: ok. 1 passed\n";

        // When
        let own = stripped_of("passes", output);

        // Then
        assert_eq!(own, "\nok from the test itself\n");
    }

    #[test]
    fn keeps_what_a_child_printed_before_libtest_started() {
        // Given — a child that dies before libtest said it started: its words are the only account
        // of why.
        let mut stripper = Stripper::new("aborts");
        let mut own = String::new();

        // When
        stripper.feed(
            "error while loading shared libraries: no such file\n",
            &mut own,
        );
        stripper.finish(&mut own);

        // Then
        assert_eq!(own, "error while loading shared libraries: no such file\n");
    }
}
