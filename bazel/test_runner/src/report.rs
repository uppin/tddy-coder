//! The one libtest report for the whole run: what `scripts/bazel-junit.ts` and the other readers of
//! a test log parse.

use std::time::Duration;

use crate::execute::TestResult;

/// `running N tests`, one test or many.
pub fn running(count: usize) -> String {
    let noun = if count == 1 { "test" } else { "tests" };
    format!("\nrunning {count} {noun}\n")
}

/// The line a test gets when it has ended, as libtest prints it.
pub fn result_line(name: &str, passed: bool, should_panic: bool) -> String {
    let mode = if should_panic { " - should panic" } else { "" };
    let word = if passed { "ok" } else { "FAILED" };
    format!("test {name}{mode} ... {word}\n")
}

/// The successes half of the report, `--show-output` only: what each test that printed something
/// printed, then their names.
pub fn successes(results: &[TestResult]) -> String {
    let mut lines = String::from("\nsuccesses:\n");
    let mut sections = String::new();
    let mut names = Vec::new();
    for result in results {
        names.push(result.name.as_str());
        // A blank line or two is libtest's own; the test printed nothing.
        if !result.output.trim().is_empty() {
            sections.push_str(&format!("---- {} stdout ----\n", result.name));
            sections.push_str(&result.output);
            sections.push('\n');
        }
    }
    if !sections.is_empty() {
        lines.push_str("\n");
        lines.push_str(&sections);
    }
    lines.push_str("\nsuccesses:\n");
    names.sort_unstable();
    for name in names {
        lines.push_str(&format!("    {name}\n"));
    }
    lines
}

/// The failures half of the report: what each failed test printed under its own heading, then their
/// names. A test whose process ended wrong has the ending said in its heading's section.
pub fn failures(failed: &[&TestResult]) -> String {
    let mut lines = String::from("\nfailures:\n");
    let mut sections = String::new();
    for result in failed {
        sections.push_str(&format!("---- {} stdout ----\n", result.name));
        sections.push_str(&result.output);
        if let Some(status) = &result.status {
            sections.push_str(status);
            sections.push('\n');
        }
        sections.push('\n');
    }
    if !sections.is_empty() {
        lines.push_str("\n");
        lines.push_str(&sections);
    }
    lines.push_str("\nfailures:\n");
    let mut names: Vec<&str> = failed.iter().map(|result| result.name.as_str()).collect();
    names.sort_unstable();
    for name in names {
        lines.push_str(&format!("    {name}\n"));
    }
    lines
}

/// The one `test result:` line: libtest's counts and the time the whole run took.
pub fn summary(
    passed: usize,
    failed: usize,
    ignored: usize,
    filtered: usize,
    elapsed: Duration,
) -> String {
    let verdict = if failed == 0 { "ok" } else { "FAILED" };
    format!(
        "\ntest result: {verdict}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; \
         {filtered} filtered out; finished in {:.2}s\n",
        elapsed.as_secs_f64()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_failure(name: &str, output: &str, status: Option<String>) -> TestResult {
        TestResult {
            name: name.to_owned(),
            passed: false,
            should_panic: false,
            output: output.to_owned(),
            status,
        }
    }

    fn a_success(name: &str, output: &str) -> TestResult {
        TestResult {
            name: name.to_owned(),
            passed: true,
            should_panic: false,
            output: output.to_owned(),
            status: None,
        }
    }

    #[test]
    fn says_running_once_for_a_single_test() {
        assert_eq!(running(1), "\nrunning 1 test\n");
    }

    #[test]
    fn says_running_tests_for_more_than_one() {
        assert_eq!(running(2), "\nrunning 2 tests\n");
    }

    #[test]
    fn names_a_passing_test_as_libtest_does() {
        assert_eq!(result_line("passes", true, false), "test passes ... ok\n");
    }

    #[test]
    fn keeps_should_panic_in_the_line_of_a_test_that_passed_by_panic() {
        assert_eq!(
            result_line("must_panic", true, true),
            "test must_panic - should panic ... ok\n"
        );
    }

    #[test]
    fn fails_a_test_in_its_line() {
        assert_eq!(
            result_line("fails", false, false),
            "test fails ... FAILED\n"
        );
    }

    #[test]
    fn a_failure_gets_a_section_of_its_own_with_what_it_printed() {
        // Given
        let failure = a_failure(
            "fails",
            "thread 'fails' panicked at sample.rs:17:5:\nthe sum is off\n",
            None,
        );

        // When
        let report = failures(&[&failure]);

        // Then
        assert_eq!(
            report,
            "\nfailures:\n\n---- fails stdout ----\nthread 'fails' panicked at sample.rs:17:5:\nthe sum is off\n\n\
             \nfailures:\n    fails\n"
        );
    }

    #[test]
    fn a_failure_that_ended_wrong_has_its_ending_in_the_section() {
        // Given
        let aborted = a_failure("aborts", "", Some("signal: 6 (SIGABRT)".to_owned()));

        // When
        let report = failures(&[&aborted]);

        // Then
        assert_eq!(report, "\nfailures:\n\n---- aborts stdout ----\nsignal: 6 (SIGABRT)\n\n\nfailures:\n    aborts\n");
    }

    #[test]
    fn the_failed_tests_are_listed_by_name() {
        // Given
        let failed = [a_failure("fails", "", None), a_failure("aborts", "", None)];

        // When
        let report = failures(&failed.iter().collect::<Vec<_>>());

        // Then
        assert!(
            report.ends_with("\nfailures:\n    aborts\n    fails\n"),
            "{report}"
        );
    }

    #[test]
    fn a_success_that_printed_something_gets_a_section_under_successes() {
        // Given
        let printed = a_success("prints_and_passes", "a line on stdout\na line on stderr\n");
        let silent = a_success("passes", "");

        // When
        let report = successes(&[printed, silent]);

        // Then
        assert_eq!(
            report,
            "\nsuccesses:\n\n---- prints_and_passes stdout ----\na line on stdout\na line on stderr\n\n\
             \nsuccesses:\n    passes\n    prints_and_passes\n"
        );
    }

    #[test]
    fn a_success_that_printed_nothing_is_only_named() {
        // Given
        let silent = a_success("passes", "");

        // When
        let report = successes(&[silent]);

        // Then
        assert_eq!(report, "\nsuccesses:\n\nsuccesses:\n    passes\n");
    }

    #[test]
    fn the_summary_says_the_counts_and_the_time() {
        // Given / When
        let report = summary(2, 1, 0, 11, Duration::from_millis(1500));

        // Then
        assert_eq!(
            report,
            "\ntest result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 11 filtered out; finished in 1.50s\n"
        );
    }
}
