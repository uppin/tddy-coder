//! Tells the words of a test from libtest's around them, in what one test's process wrote.
//!
//! The process runs `<program> --exact <name> --nocapture --test-threads=2`. With more than one thread
//! libtest writes nothing about a test before it has ended (the slow-test word apart, which the runner
//! says itself and is taken out below), so its words are, in this order:
//! "running 1 test"; `test <name>[ - should panic] ... ok` or `... FAILED`, on the line the test may have
//! left unfinished; and the summary. Only these are taken out, each once: a test may print an "ok" or
//! another suite's summary, and what it printed is what explains its failure.

/// Where the process is in libtest's report.
#[derive(PartialEq)]
enum At {
    BeforeTheRun,
    TheTest,
    TheSummary,
    AfterTheRun,
}

pub struct Words {
    name: String,
    at: At,
    /// In the summary: under `---- <name> stdout ----`, where libtest adds a reason of its own.
    in_reason: bool,
    should_panic: bool,
    passed: bool,
    /// The bytes of the line that has not ended yet: a read can stop in the middle of a character.
    unfinished: Vec<u8>,
}

impl Words {
    pub fn of(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            at: At::BeforeTheRun,
            in_reason: false,
            should_panic: false,
            passed: false,
            unfinished: Vec::new(),
        }
    }

    /// Whether libtest announced the test with `- should panic`.
    pub fn should_panic(&self) -> bool {
        self.should_panic
    }

    /// Whether libtest summed the run up as one test that passed.
    pub fn passed(&self) -> bool {
        self.passed
    }

    /// Whether libtest reported how the test ended.
    pub fn has_a_result(&self) -> bool {
        self.at == At::AfterTheRun
    }

    /// Takes what the process wrote; the test's own complete lines are appended to `own`.
    pub fn take(&mut self, written: &[u8], own: &mut String) {
        self.unfinished.extend_from_slice(written);
        while let Some(end) = self.unfinished.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.unfinished.drain(..=end).collect();
            self.take_line(&String::from_utf8_lossy(&line[..end]), own);
        }
    }

    /// Takes the line the process left unfinished when it ended.
    pub fn finish(&mut self, own: &mut String) {
        let line = std::mem::take(&mut self.unfinished);
        if !line.is_empty() {
            self.take_line(&String::from_utf8_lossy(&line), own);
        }
    }

    fn take_line(&mut self, line: &str, own: &mut String) {
        match self.at {
            At::BeforeTheRun => {
                if line == "running 1 test" {
                    self.at = At::TheTest;
                } else if !line.is_empty() {
                    keep(line, own);
                }
            }
            At::TheTest => {
                if let Some((before, should_panic)) = result_of(&self.name, line) {
                    self.should_panic = should_panic;
                    self.at = At::TheSummary;
                    if !before.is_empty() {
                        keep(before, own);
                    }
                } else if line != format!("test {} has been running for over 60 seconds", self.name)
                {
                    keep(line, own);
                }
            }
            At::TheSummary => {
                if line.starts_with("test result: ") {
                    self.passed = line.starts_with("test result: ok. 1 passed; ");
                    self.at = At::AfterTheRun;
                } else if line == format!("---- {} stdout ----", self.name) {
                    self.in_reason = true;
                } else if line == "failures:" {
                    self.in_reason = false;
                } else if self.in_reason && !line.is_empty() {
                    keep(line, own);
                }
            }
            At::AfterTheRun => {
                if !line.is_empty() {
                    keep(line, own);
                }
            }
        }
    }
}

fn keep(line: &str, own: &mut String) {
    own.push_str(line);
    own.push('\n');
}

/// What stands before libtest's result on the line that ends the test, and whether the test had to panic.
fn result_of<'a>(name: &str, line: &'a str) -> Option<(&'a str, bool)> {
    let announced = line
        .strip_suffix(" ... ok")
        .or_else(|| line.strip_suffix(" ... FAILED"))?;
    let named = announced.strip_suffix(" - should panic");
    let before = named
        .unwrap_or(announced)
        .strip_suffix(name)?
        .strip_suffix("test ")?;
    Some((before, named.is_some()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSED: &str = "\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s\n\n";
    const FAILED: &str = "\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s\n\n";

    /// The words of the test `it`, and what libtest said about it.
    fn read(written: &str) -> (String, Words) {
        let mut words = Words::of("it");
        let mut own = String::new();
        words.take(written.as_bytes(), &mut own);
        words.finish(&mut own);
        (own, words)
    }

    #[test]
    fn keeps_what_a_passing_test_printed_and_nothing_else() {
        let (own, words) = read(&format!(
            "\nrunning 1 test\nfirst\n\nsecond\ntest it ... ok\n{PASSED}"
        ));

        assert_eq!(own, "first\n\nsecond\n");
        assert!(words.passed() && words.has_a_result());
    }

    #[test]
    fn keeps_lines_that_look_like_libtests() {
        let printed = "running 1 test\nok\nFAILED\ntest other ... ok\ntest result: ok. 1 passed; 0 failed\nfailures:\n";
        let (own, words) = read(&format!(
            "\nrunning 1 test\n{printed}test it ... FAILED\n\nfailures:\n\nfailures:\n    it\n{FAILED}"
        ));

        assert_eq!(own, printed);
        assert!(!words.passed() && words.has_a_result());
    }

    #[test]
    fn keeps_the_words_a_test_left_on_the_line_of_its_result() {
        let (own, _) = read(&format!(
            "\nrunning 1 test\nno newlinetest it ... ok\n{PASSED}"
        ));

        assert_eq!(own, "no newline\n");
    }

    #[test]
    fn keeps_the_reason_libtest_gives_itself() {
        let (own, words) = read(&format!(
            "\nrunning 1 test\ntest it - should panic ... FAILED\n\nfailures:\n\n---- it stdout ----\nnote: test did not panic as expected\n\nfailures:\n    it\n{FAILED}"
        ));

        assert_eq!(own, "note: test did not panic as expected\n");
        assert!(words.should_panic());
    }

    #[test]
    fn keeps_what_a_process_said_that_never_got_to_its_test() {
        let (own, words) = read("error while loading shared libraries: no such file\n");

        assert_eq!(own, "error while loading shared libraries: no such file\n");
        assert!(!words.has_a_result());
    }

    #[test]
    fn has_no_result_when_the_process_ended_before_its_summary() {
        let (own, words) =
            read("\nrunning 1 test\ntest result: ok. 1 passed; 0 failed\nunfinished");

        assert_eq!(own, "test result: ok. 1 passed; 0 failed\nunfinished\n");
        assert!(!words.passed() && !words.has_a_result());
    }

    #[test]
    fn leaves_the_word_on_a_slow_test_to_the_runner() {
        let (own, _) = read(&format!(
            "\nrunning 1 test\ntest it has been running for over 60 seconds\ntest it ... ok\n{PASSED}"
        ));

        assert_eq!(own, "");
    }

    #[test]
    fn puts_together_a_line_and_a_character_that_two_reads_took_apart() {
        let written = format!("\nrunning 1 test\n✓ done\ntest it ... ok\n{PASSED}");
        let inside_the_mark = written.find('✓').expect("the mark") + 1;
        let (first, rest) = written.as_bytes().split_at(inside_the_mark);
        let mut words = Words::of("it");
        let mut own = String::new();

        words.take(first, &mut own);
        words.take(rest, &mut own);

        assert_eq!(own, "✓ done\n");
    }
}
