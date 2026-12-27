//! Runs a Rust test binary with every test in a process of its own.
//!
//!   test_runner <test program> [<libtest argument>...]
//!
//! `.bazelrc` puts this binary in front of every test (`--run_under`). It acts only when
//! `TDDY_PROCESS_PER_TEST=1` is in its environment, which `tddy_rust_crate` sets on every `rust_test`
//! it declares; any other program it replaces itself with, arguments and all. For a marked binary it
//! starts one process per selected test and prints one libtest report, so what reads a test log
//! (`scripts/bazel-junit.ts`, `scripts/bazel-acceptance.sh`, `scripts/bazel-test.sh`,
//! `scripts/bazel-vm-tests.sh`) stays as it is.

mod execute;
mod listing;
mod options;
mod report;
mod strip;

use std::ffi::{OsStr, OsString};
use std::io::Write as _;
use std::os::unix::process::CommandExt as _;
use std::time::Instant;

use execute::TestResult;
use options::Options;

/// What `tddy_rust_crate` puts in the environment of every Rust test.
const MARKER: &str = "TDDY_PROCESS_PER_TEST";

fn main() {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(program) = arguments.first() else {
        fail("usage: test_runner <test program> [<argument>...]");
    };
    let rest = &arguments[1..];
    let marked = std::env::var_os(MARKER).is_some_and(|value| value == "1");
    // `--list` and `--help` name no test to split: the suite answers them itself.
    let answers_itself = rest.iter().any(|argument| {
        argument.as_os_str() == "--list"
            || argument.as_os_str() == "--help"
            || argument.as_os_str() == "-h"
    });
    if !marked || answers_itself {
        replace_with(program, rest);
    }
    let options = match Options::parse(rest, std::env::var_os("RUST_TEST_THREADS")) {
        Ok(options) => options,
        Err(message) => fail(&message),
    };
    std::process::exit(run_marked(program, &options));
}

/// Runs a marked suite and returns the process's exit code: 0 every selected test passed, 101 when
/// one did not.
fn run_marked(program: &OsStr, options: &Options) -> i32 {
    let started = Instant::now();
    let selected =
        listing::selected(program, &options.selection).unwrap_or_else(|message| fail(&message));
    let (ignored, forward) = if options.selection.ignored {
        (Vec::new(), Some("--ignored"))
    } else if options.selection.include_ignored {
        (Vec::new(), Some("--include-ignored"))
    } else {
        let ignored = listing::ignored_among(program, &options.selection)
            .unwrap_or_else(|message| fail(&message));
        (ignored, None)
    };
    let total = listing::all(program)
        .unwrap_or_else(|message| fail(&message))
        .len();
    let running = selected.len();

    print_flush(&report::running(running));
    if !ignored.is_empty() {
        let reasons =
            execute::ignored_lines(program, &ignored).unwrap_or_else(|message| fail(&message));
        print_flush(&reasons);
    }

    let to_run: Vec<String> = match forward {
        Some(_) => selected,
        None => selected
            .iter()
            .filter(|name| !ignored.contains(name))
            .cloned()
            .collect(),
    };
    let results = execute::run_all(
        program,
        &to_run,
        options.threads,
        options.nocapture,
        forward,
    )
    .unwrap_or_else(|message| fail(&message));

    let failed: Vec<&TestResult> = results.iter().filter(|result| !result.passed).collect();
    if options.show_output {
        print_flush(&report::successes(&results));
    }
    if !failed.is_empty() {
        print_flush(&report::failures(&failed));
    }
    print_flush(&report::summary(
        results.len() - failed.len(),
        failed.len(),
        ignored.len(),
        total.saturating_sub(running),
        started.elapsed(),
    ));
    if failed.is_empty() {
        0
    } else {
        101
    }
}

/// Hands the process over to the program, arguments and all.
fn replace_with(program: &OsStr, arguments: &[OsString]) -> ! {
    let error = std::process::Command::new(program).args(arguments).exec();
    fail(&format!("{}: {error}", program.to_string_lossy()));
}

fn print_flush(text: &str) {
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .expect("the runner's own output is written");
    stdout.flush().expect("the runner's own output is flushed");
}

/// Says why nothing ran and exits; no fallback runs the tests another way.
fn fail(message: &str) -> ! {
    eprintln!("test_runner: {message}");
    std::process::exit(2);
}
