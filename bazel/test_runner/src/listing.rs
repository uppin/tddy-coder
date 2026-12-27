//! Asks the suite which tests the selection names: `<program> <selection> --list --format terse`.

use std::ffi::OsStr;
use std::process::Command;

use crate::options::Selection;

/// Every test the suite has: what the filtered-out count is counted from.
pub fn all(program: &OsStr) -> Result<Vec<String>, String> {
    listed(program, &Selection::default(), &[])
}

/// The tests the selection names. With `--ignored` the ignored tests are the selection.
pub fn selected(program: &OsStr, selection: &Selection) -> Result<Vec<String>, String> {
    listed(program, selection, &[])
}

/// The ignored tests among the selected ones: the same listing with `--ignored`.
pub fn ignored_among(program: &OsStr, selection: &Selection) -> Result<Vec<String>, String> {
    listed(program, selection, &["--ignored"])
}

fn listed(program: &OsStr, selection: &Selection, extra: &[&str]) -> Result<Vec<String>, String> {
    let mut command = Command::new(program);
    command.args(&selection.filters);
    if selection.exact {
        command.arg("--exact");
    }
    for skip in &selection.skip {
        command.arg("--skip").arg(skip);
    }
    if selection.ignored {
        command.arg("--ignored");
    }
    command.args(extra);
    command.args(["--list", "--format", "terse"]);
    let answer = command
        .output()
        .map_err(|error| format!("{} --list: {error}", program.to_string_lossy()))?;
    if !answer.status.success() {
        return Err(format!(
            "{} --list failed: {}{}",
            program.to_string_lossy(),
            String::from_utf8_lossy(&answer.stdout),
            String::from_utf8_lossy(&answer.stderr),
        ));
    }
    Ok(tests_in(&String::from_utf8_lossy(&answer.stdout)))
}

/// The tests in a terse listing: one `name: test` line each.
fn tests_in(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_tests_of_a_terse_listing() {
        // Given
        let listing = "passes: test\nfails: test\n";

        // When
        let names = tests_in(listing);

        // Then
        assert_eq!(names, vec!["passes", "fails"]);
    }

    #[test]
    fn leaves_benchmarks_and_other_lines_out() {
        // Given
        let listing = "a_bench: bench\nrunning 1 test\npasses: test\n";

        // When
        let names = tests_in(listing);

        // Then
        assert_eq!(names, vec!["passes"]);
    }
}
