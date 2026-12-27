//! What a test target prints and how it ends when `test_runner` runs it, over the suite in `sample.rs`.
//! `scripts/bazel-junit.ts`, `scripts/bazel-acceptance.sh`, `scripts/bazel-test.sh` and
//! `scripts/bazel-vm-tests.sh` read this output, so it has to stay what libtest prints.

use std::io::{BufRead as _, BufReader, Read as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// What `tddy_rust_crate` puts in the environment of every Rust test.
const MARKER: (&str, &str) = ("TDDY_PROCESS_PER_TEST", "1");

struct Run {
    code: Option<i32>,
    output: String,
}

impl Run {
    fn passed(self) -> Self {
        assert_eq!(self.code, Some(0), "{}", self.output);
        self
    }

    fn failed(self) -> Self {
        assert_eq!(self.code, Some(101), "{}", self.output);
        self
    }

    fn says(self, line: &str) -> Self {
        assert!(self.has(line), "no line `{line}` in:\n{}", self.output);
        self
    }

    fn never_says(self, line: &str) -> Self {
        assert!(!self.has(line), "a line `{line}` in:\n{}", self.output);
        self
    }

    /// The one summary, up to the time it took.
    fn sums_up(self, counts: &str) -> Self {
        let summaries: Vec<&str> = self.starting_with("test result: ");
        assert_eq!(summaries.len(), 1, "one summary in:\n{}", self.output);
        assert!(
            summaries[0].starts_with(&format!("test result: {counts}; finished in ")),
            "`{counts}` in:\n{}",
            self.output
        );
        self
    }

    fn has(&self, line: &str) -> bool {
        self.output.lines().any(|printed| printed == line)
    }

    fn starting_with(&self, start: &str) -> Vec<&str> {
        self.output
            .lines()
            .filter(|line| line.starts_with(start))
            .collect()
    }

    /// The lines under `---- <test> stdout ----`, up to the next heading.
    fn section_of(&self, test: &str) -> Vec<&str> {
        self.output
            .lines()
            .skip_while(|line| *line != format!("---- {test} stdout ----"))
            .skip(1)
            .take_while(|line| {
                !line.starts_with("---- ") && *line != "failures:" && *line != "successes:"
            })
            .filter(|line| !line.is_empty())
            .collect()
    }
}

fn an_empty_directory() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory =
        PathBuf::from(std::env::var_os("TEST_TMPDIR").expect("TEST_TMPDIR")).join(format!(
            "sample-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir(&directory).expect("a directory for the sample");
    directory
}

fn runfile(variable: &str) -> PathBuf {
    std::env::current_dir()
        .expect("the runfiles directory")
        .join(std::env::var_os(variable).expect("set in BUILD.bazel"))
}

/// The runner in front of the sample, as Bazel starts it for a marked target.
fn the_sample(arguments: &[&str]) -> Command {
    let mut command = Command::new(runfile("TEST_RUNNER"));
    command
        .arg(runfile("SAMPLE"))
        .args(arguments)
        .env(MARKER.0, MARKER.1)
        .env("SAMPLE_DIRECTORY", an_empty_directory())
        .env_remove("RUST_TEST_THREADS")
        .stdin(Stdio::null());
    command
}

fn run(command: &mut Command) -> Run {
    let ended = command.output().expect("the runner starts");
    let mut output = String::from_utf8_lossy(&ended.stdout).into_owned();
    output += &String::from_utf8_lossy(&ended.stderr);
    Run {
        code: ended.status.code(),
        output,
    }
}

#[test]
fn a_program_nobody_marked_runs_as_it_is() {
    let mut command = Command::new(runfile("TEST_RUNNER"));
    command
        .args([
            "/bin/sh",
            "-c",
            "echo \"got $1\"; exit 7",
            "sh",
            "--nocapture",
        ])
        .env_remove(MARKER.0);

    let run = run(&mut command);

    assert_eq!(run.code, Some(7), "{}", run.output);
    assert_eq!(run.output, "got --nocapture\n");
}

#[test]
fn tests_of_an_unmarked_suite_share_a_process() {
    run(the_sample(&["env_", "--test-threads=1"]).env_remove(MARKER.0)).failed();
}

#[test]
fn every_test_has_a_process_of_its_own() {
    run(&mut the_sample(&["env_"]))
        .passed()
        .says("running 2 tests")
        .says("test env_one ... ok")
        .says("test env_two ... ok")
        .sums_up("ok. 2 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out");
}

#[test]
fn a_failure_is_reported_as_libtest_reports_it() {
    let run = run(&mut the_sample(&["--exact", "passes", "fails"]))
        .failed()
        .says("test passes ... ok")
        .says("test fails ... FAILED")
        .says("    fails")
        .sums_up("FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 14 filtered out");

    let section = run.section_of("fails");
    assert!(
        section[0].starts_with("thread 'fails' ") && section[0].contains("panicked at "),
        "{section:?}"
    );
    assert!(section[1].contains("the sum is off"), "{section:?}");
}

#[test]
fn a_test_that_should_have_panicked_says_that_it_did_not() {
    let run = run(&mut the_sample(&["--exact", "never_panics"])).failed();
    let section = run.section_of("never_panics").join("\n");
    assert!(
        section.contains("test did not panic as expected"),
        "{section}"
    );
}

#[test]
fn words_of_a_test_that_look_like_libtests_are_kept_with_all_that_follows() {
    let run = run(&mut the_sample(&["--exact", "says_ok_and_fails"])).failed();
    let section = run.section_of("says_ok_and_fails");
    assert_eq!(
        section[..2],
        ["ok", "test result: ok. 1 passed; as another suite said"]
    );
    assert!(section.join("\n").contains("after the ok"), "{section:?}");
}

#[test]
fn a_test_that_exits_with_a_status_says_which() {
    let run = run(&mut the_sample(&["--exact", "exits_with_three"])).failed();
    let section = run.section_of("exits_with_three").join("\n");
    assert!(section.contains("exit status: 3"), "{section}");
}

#[test]
fn one_at_a_time_means_in_the_order_of_the_list() {
    let run = run(&mut the_sample(&[
        "--test-threads=1",
        "--exact",
        "passes",
        "env_two",
        "env_one",
    ]))
    .passed();
    assert_eq!(
        run.starting_with("test ")[..3],
        [
            "test env_one ... ok",
            "test env_two ... ok",
            "test passes ... ok"
        ]
    );
}

#[test]
fn a_thread_count_that_is_no_number_is_refused() {
    let run = run(the_sample(&["passes"]).env("RUST_TEST_THREADS", "many"));
    assert_eq!(run.code, Some(2), "{}", run.output);
    assert!(run.output.contains("RUST_TEST_THREADS"), "{}", run.output);
}

#[test]
fn what_each_process_says_about_itself_is_not_repeated() {
    let run = run(&mut the_sample(&[
        "--exact",
        "passes",
        "fails",
        "--nocapture",
    ]));

    assert_eq!(run.starting_with("running "), ["running 2 tests"]);
    assert_eq!(run.starting_with("test passes"), ["test passes ... ok"]);
    assert_eq!(run.starting_with("test fails"), ["test fails ... FAILED"]);
    assert_eq!(run.starting_with("test result: ").len(), 1);
}

#[test]
fn a_test_that_has_to_panic_passes_when_it_does() {
    let run = run(&mut the_sample(&["--exact", "must_panic"]))
        .passed()
        .sums_up("ok. 1 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out");
    assert_eq!(run.starting_with("test must_panic").len(), 1);
}

#[test]
fn a_passing_test_keeps_its_output_to_itself() {
    run(&mut the_sample(&["--exact", "prints_and_passes"]))
        .passed()
        .never_says("a line on stdout")
        .never_says("a line on stderr");
}

/// `scripts/bazel-acceptance.sh` finds a test that skipped itself in this section.
#[test]
fn show_output_names_the_test_that_printed() {
    let run = run(&mut the_sample(&[
        "--show-output",
        "--exact",
        "passes",
        "prints_and_passes",
    ]))
    .passed()
    .says("successes:");

    let section = run.section_of("prints_and_passes");
    assert_eq!(section[..2], ["a line on stdout", "a line on stderr"]);
    assert!(!run.has("---- passes stdout ----"), "{}", run.output);
}

#[test]
fn nocapture_prints_what_a_test_says_on_lines_of_its_own() {
    run(&mut the_sample(&[
        "--nocapture",
        "--exact",
        "prints_and_passes",
    ]))
    .passed()
    .says("a line on stdout")
    .says("a line on stderr")
    .says("test prints_and_passes ... ok");
}

/// A VM suite runs for an hour: its log has to move meanwhile.
#[test]
fn nocapture_prints_while_the_test_runs() {
    let directory = an_empty_directory();
    let mut runner = the_sample(&["--nocapture", "--exact", "prints_then_waits"])
        .env("SAMPLE_DIRECTORY", &directory)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the runner starts");
    let mut stdout = BufReader::new(runner.stdout.take().expect("piped"));

    let mut line = String::new();
    while line.trim_end() != "read me while I run" {
        line.clear();
        assert_ne!(
            stdout.read_line(&mut line).expect("output"),
            0,
            "it never said so"
        );
    }
    std::fs::write(directory.join("read"), "").expect("the mark");

    let mut rest = String::new();
    stdout.read_to_string(&mut rest).expect("the rest");
    assert!(runner.wait().expect("its end").success(), "{rest}");
}

#[test]
fn an_ignored_test_is_named_with_its_reason_and_not_run() {
    run(&mut the_sample(&["--exact", "passes", "is_ignored"]))
        .passed()
        .says("running 2 tests")
        .says("test is_ignored ... ignored, needs a printer")
        .sums_up("ok. 1 passed; 0 failed; 1 ignored; 0 measured; 14 filtered out");
}

#[test]
fn ignored_runs_only_the_ignored_tests() {
    run(&mut the_sample(&["--ignored"]))
        .passed()
        .says("test is_ignored ... ok")
        .sums_up("ok. 1 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out");
}

#[test]
fn include_ignored_runs_both() {
    run(&mut the_sample(&[
        "--include-ignored",
        "--exact",
        "passes",
        "is_ignored",
    ]))
    .passed()
    .says("test passes ... ok")
    .says("test is_ignored ... ok")
    .sums_up("ok. 2 passed; 0 failed; 0 ignored; 0 measured; 14 filtered out");
}

#[test]
fn skip_leaves_tests_out() {
    run(&mut the_sample(&["env_", "--skip", "env_two"]))
        .passed()
        .says("test env_one ... ok")
        .sums_up("ok. 1 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out");
}

#[test]
fn a_name_nothing_matches_runs_nothing_and_passes() {
    run(&mut the_sample(&["no_such_test"]))
        .passed()
        .says("running 0 tests")
        .sums_up("ok. 0 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out");
}

#[test]
fn a_test_that_aborts_fails_alone() {
    let run = run(&mut the_sample(&["--exact", "aborts", "passes", "env_one"]))
        .failed()
        .says("test aborts ... FAILED")
        .says("test passes ... ok")
        .says("test env_one ... ok")
        .sums_up("FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 13 filtered out");
    let section = run.section_of("aborts").join("\n");
    assert!(section.contains("signal: 6"), "{section}");
}

/// Its status is 0, which alone would read as a pass.
#[test]
fn a_test_that_exits_before_it_has_a_result_fails() {
    let run = run(&mut the_sample(&["--exact", "exits_early"]))
        .failed()
        .says("test exits_early ... FAILED");
    let section = run.section_of("exits_early").join("\n");
    assert!(section.contains("reported no result"), "{section}");
}

#[test]
fn a_child_a_test_leaves_behind_does_not_hold_the_run() {
    let started = Instant::now();
    run(&mut the_sample(&["--exact", "leaves_a_child_running"])).passed();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn tests_run_at_the_same_time() {
    run(&mut the_sample(&["meets_", "--test-threads", "2"])).passed();
}

#[test]
fn one_test_thread_runs_one_test_at_a_time() {
    run(&mut the_sample(&["meets_", "--test-threads=1"])).failed();
    run(the_sample(&["meets_"]).env("RUST_TEST_THREADS", "1")).failed();
}

/// An option that changed nothing would be taken for one that worked.
#[test]
fn an_option_the_runner_does_not_know_is_refused() {
    let run = run(&mut the_sample(&["--shuffle", "passes"]));
    assert_eq!(run.code, Some(2), "{}", run.output);
    assert!(run.output.contains("--shuffle"), "{}", run.output);
    assert!(run.starting_with("test ").is_empty(), "{}", run.output);
}

#[test]
fn list_is_answered_by_the_suite_itself() {
    run(&mut the_sample(&["--list", "--format", "terse", "env_"]))
        .passed()
        .says("env_one: test")
        .says("env_two: test");
}
