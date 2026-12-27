//! The libtest arguments the runner takes, and the selection they describe.
//!
//! Every other option is refused with its name: one that changed nothing silently would be taken
//! for one that worked. `--color` alone is accepted with its value and changes nothing here: its
//! colours are libtest's and the tests' own, which reach the log without the runner.

use std::ffi::OsString;

/// How many tests run at once: `--test-threads`, else `RUST_TEST_THREADS`, else the CPUs.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub threads: usize,
    pub nocapture: bool,
    pub show_output: bool,
    pub selection: Selection,
}

/// What selects the tests: libtest's name filters and its ignored-test switches.
#[derive(Debug, Default, PartialEq)]
pub struct Selection {
    pub filters: Vec<OsString>,
    pub exact: bool,
    pub skip: Vec<OsString>,
    /// `--ignored`: the ignored tests are the run.
    pub ignored: bool,
    /// `--include-ignored`: the ignored tests run with the rest.
    pub include_ignored: bool,
}

impl Options {
    /// Reads the arguments of a marked suite. An option the runner does not take is an error naming
    /// it; nothing runs. `rust_test_threads` is the variable's value.
    pub fn parse(
        arguments: &[OsString],
        rust_test_threads: Option<OsString>,
    ) -> Result<Self, String> {
        let mut threads = None;
        let mut nocapture = false;
        let mut show_output = false;
        let mut selection = Selection::default();
        let mut remaining = arguments.iter();
        while let Some(argument) = remaining.next() {
            let name = argument.to_string_lossy();
            if let Some(value) = name.strip_prefix("--test-threads=") {
                threads = Some(threads_of("--test-threads", value)?);
            } else if argument.as_os_str() == "--test-threads" {
                let value = remaining.next().ok_or("--test-threads needs a number")?;
                threads = Some(threads_of("--test-threads", &value.to_string_lossy())?);
            } else if argument.as_os_str() == "--nocapture"
                || argument.as_os_str() == "--no-capture"
            {
                nocapture = true;
            } else if argument.as_os_str() == "--show-output" {
                show_output = true;
            } else if argument.as_os_str() == "--color" {
                remaining.next().ok_or("--color needs a value")?;
            } else if name.starts_with("--color=") {
                // The colours are libtest's and the tests' own; the runner prints none.
            } else if argument.as_os_str() == "--exact" {
                selection.exact = true;
            } else if argument.as_os_str() == "--skip" {
                let skip = remaining.next().ok_or("--skip needs a name")?;
                selection.skip.push(skip.clone());
            } else if let Some(skip) = name.strip_prefix("--skip=") {
                selection.skip.push(OsString::from(skip));
            } else if argument.as_os_str() == "--ignored" {
                selection.ignored = true;
            } else if argument.as_os_str() == "--include-ignored" {
                selection.include_ignored = true;
            } else if is_an_option(argument) {
                return Err(format!("unknown option {name}"));
            } else {
                selection.filters.push(argument.clone());
            }
        }
        if selection.ignored && selection.include_ignored {
            return Err("--ignored and --include-ignored exclude each other".to_owned());
        }
        let threads = match (threads, rust_test_threads) {
            (Some(threads), _) => threads,
            (None, Some(value)) => threads_of("RUST_TEST_THREADS", &value.to_string_lossy())?,
            (None, None) => cpus(),
        };
        Ok(Self {
            threads,
            nocapture,
            show_output,
            selection,
        })
    }
}

/// An argument that names an option, as libtest sees them: one that starts with `-`, `-` apart.
fn is_an_option(argument: &OsString) -> bool {
    let name = argument.to_string_lossy();
    name.starts_with('-') && name != "-"
}

fn threads_of(setting: &str, value: &str) -> Result<usize, String> {
    value
        .parse::<usize>()
        .ok()
        .filter(|threads| *threads > 0)
        .ok_or_else(|| format!("{setting} takes a number of threads, not `{value}`"))
}

/// The CPUs, as libtest counts them.
fn cpus() -> usize {
    std::thread::available_parallelism().map_or(1, |cpus| cpus.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Options, String> {
        parse_with(arguments, None)
    }

    fn parse_with(arguments: &[&str], rust_test_threads: Option<&str>) -> Result<Options, String> {
        let arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
        Options::parse(&arguments, rust_test_threads.map(OsString::from))
    }

    #[test]
    fn takes_as_many_threads_as_cpus_when_nothing_names_a_count() {
        // When
        let options = parse(&[]).expect("no arguments are taken");

        // Then
        assert_eq!(
            options.threads,
            std::thread::available_parallelism().map_or(1, |cpus| cpus.get())
        );
        assert!(!options.nocapture);
        assert!(!options.show_output);
        assert_eq!(options.selection, Selection::default());
    }

    #[test]
    fn reads_rust_test_threads_when_no_option_names_a_thread_count() {
        // When
        let named_by_variable = parse_with(&[], Some("2")).expect("a count is taken");
        let named_by_both = parse_with(&["--test-threads=3"], Some("2")).expect("a count is taken");

        // Then
        assert_eq!(named_by_variable.threads, 2);
        assert_eq!(named_by_both.threads, 3);
    }

    #[test]
    fn refuses_both_ways_to_take_ignored_tests_at_once() {
        assert!(parse(&["--ignored", "--include-ignored"]).is_err());
    }

    #[test]
    fn takes_the_thread_count_in_both_spellings() {
        // When
        let joined = parse(&["--test-threads=3"]).expect("a thread count is taken");
        let separate = parse(&["--test-threads", "3"]).expect("a thread count is taken");

        // Then
        assert_eq!(joined.threads, 3);
        assert_eq!(separate.threads, 3);
    }

    #[test]
    fn takes_no_capture_as_nocapture() {
        // When
        let options = parse(&["--no-capture"]).expect("--no-capture is taken");

        // Then
        assert!(options.nocapture);
    }

    #[test]
    fn collects_the_selection_options() {
        // When
        let options = parse(&["--exact", "plan_", "--skip", "a", "--skip=b", "--ignored"])
            .expect("a selection is taken");

        // Then
        assert_eq!(options.selection.filters, vec![OsString::from("plan_")]);
        assert!(options.selection.exact);
        assert_eq!(
            options.selection.skip,
            vec![OsString::from("a"), OsString::from("b")]
        );
        assert!(options.selection.ignored);
        assert!(!options.selection.include_ignored);
    }

    #[test]
    fn takes_a_color_value_it_does_not_use() {
        // When
        let options =
            parse(&["--color", "always", "plan_"]).expect("--color and its value are taken");

        // Then
        assert_eq!(options.selection.filters, vec![OsString::from("plan_")]);
    }

    #[test]
    fn refuses_an_option_it_does_not_know_and_names_it() {
        // When
        let refused = parse(&["--shuffle", "passes"]);

        // Then
        assert_eq!(refused.unwrap_err(), "unknown option --shuffle");
    }

    #[test]
    fn refuses_a_thread_count_that_names_no_threads() {
        // When
        let zero = parse(&["--test-threads=0"]);
        let word = parse(&["--test-threads", "many"]);

        // Then
        assert!(zero.is_err());
        assert!(word.is_err());
        assert!(parse_with(&[], Some("many")).is_err());
    }

    #[test]
    fn refuses_an_option_that_is_missing_its_value() {
        // When
        let refused = parse(&["--skip"]);

        // Then
        assert!(refused.is_err());
    }
}
