//! Who builds the instrumented test harnesses a capture runs: the crate's own build system.
//!
//! A capture runs each test of a crate alone and reads its coverage profile. That needs the crate's test
//! binaries, instrumented, and nothing else from the build; this is the seam where cargo or Bazel makes them.
//! Which of the two depends on the crate's files alone ([`HarnessSource::for_crate`]), and neither stands in
//! for the other: a Bazel build or query that fails fails the capture.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::{AnalysisError, Result};

pub(crate) mod bazel;
pub(crate) mod cargo;

/// Where a crate's instrumented test harnesses come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessSource {
    /// `cargo test --no-run` in the crate's directory.
    Cargo,
    /// `bazel build` of the crate's test targets.
    Bazel {
        /// The directory of `MODULE.bazel`.
        workspace: PathBuf,
        /// The crate's Bazel package: `//packages/tddy-core`.
        package: String,
    },
}

impl HarnessSource {
    /// The source for the crate at `manifest_dir`: Bazel when it has a `BUILD.bazel` and a directory above it
    /// has a `MODULE.bazel`, cargo otherwise.
    pub fn for_crate(fs: &dyn tddy_fs_contract::Fs, manifest_dir: &Path) -> Self {
        if !is_file(fs, &manifest_dir.join("BUILD.bazel")) {
            return Self::Cargo;
        }
        manifest_dir
            .ancestors()
            .find(|dir| is_file(fs, &dir.join("MODULE.bazel")))
            .map_or(Self::Cargo, |workspace| Self::Bazel {
                workspace: workspace.to_path_buf(),
                package: package_label(workspace, manifest_dir),
            })
    }

    /// Build the instrumented harnesses of the crate at `manifest_dir`, an absolute path.
    pub(crate) fn build(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        manifest_dir: &Path,
    ) -> Result<Harnesses> {
        match self {
            Self::Cargo => cargo::build(fs, manifest_dir),
            Self::Bazel { workspace, package } => bazel::build(
                fs,
                &bazel::Bazel::on_this_host(workspace)?,
                manifest_dir,
                package,
            ),
        }
    }
}

fn is_file(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> bool {
    fs.metadata_follow(path)
        .is_ok_and(|metadata| metadata.kind == tddy_fs_contract::FsKind::File)
}

/// The Bazel package of the directory `manifest_dir` inside `workspace`: `//` and its path.
fn package_label(workspace: &Path, manifest_dir: &Path) -> String {
    let below = manifest_dir.strip_prefix(workspace).unwrap_or(manifest_dir);
    let segments: Vec<_> = below
        .components()
        .map(|segment| segment.as_os_str().to_string_lossy())
        .collect();
    format!("//{}", segments.join("/"))
}

/// The arguments of the Bazel build that instruments `package` and compiles its Rust tests. Only the crate
/// under analysis is instrumented: a dependency's coverage is not in the report, and paying for it slows
/// every test of the capture.
pub fn instrumented_build_arguments(package: &str) -> Vec<String> {
    let mut arguments = vec!["build".to_string()];
    arguments.extend(instrumented_configuration(package));
    arguments.push(format!("{package}:all"));
    arguments
}

/// The flags every analysis and build of a capture shares, so that they agree on where the outputs are and on
/// what a test's environment holds.
fn instrumented_configuration(package: &str) -> [String; 2] {
    [
        "--config=coverage-harness".to_string(),
        format!(
            "--instrumentation_filter=^{}[/:]",
            literal_in_regex(package)
        ),
    ]
}

/// `text` as a regular expression matching it and nothing else, for one entry of Bazel's comma-separated
/// filter list.
fn literal_in_regex(text: &str) -> String {
    let mut literal = String::with_capacity(text.len());
    for character in text.chars() {
        if r"\.+*?()[]{}|^$,".contains(character) {
            literal.push('\\');
        }
        literal.push(character);
    }
    literal
}

/// The harness binaries `bazel cquery --output=files` printed for `package`, resolved against `execution_root`.
///
/// # Errors
///
/// An empty answer is an error that names the package: a capture of no tests reports every function as
/// uncovered, which is a wrong answer and not an empty one.
pub fn harnesses_from_query(
    package: &str,
    execution_root: &Path,
    printed: &str,
) -> Result<Vec<PathBuf>> {
    let harnesses: Vec<PathBuf> = printed
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| execution_root.join(line))
        .collect();
    if harnesses.is_empty() {
        return Err(no_test_harness(package));
    }
    Ok(harnesses)
}

fn no_test_harness(package: &str) -> AnalysisError {
    AnalysisError::Bazel(format!(
        "{package} has no rust_test target to capture: a capture of no tests would report every function as \
         uncovered"
    ))
}

/// What one build made for a capture to run.
#[derive(Debug)]
pub(crate) struct Harnesses {
    pub(crate) harnesses: Vec<TestHarness>,
    pub(crate) tools: LlvmTools,
    /// What a relative source path in llvm-cov's export is relative to.
    pub(crate) source_root: PathBuf,
    /// What the capture has to say about tests it does not run, or runs outside the build system's own
    /// sandbox.
    pub(crate) notices: Vec<String>,
    /// A directory made for this capture alone, removed when it ends.
    pub(crate) scratch: Option<PathBuf>,
}

/// The `llvm-cov` and `llvm-profdata` of the toolchain that built the harnesses: a profile is only readable by
/// the LLVM that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LlvmTools {
    pub(crate) cov: PathBuf,
    pub(crate) profdata: PathBuf,
}

/// One instrumented libtest harness, whoever built it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestHarness {
    /// The binary to enumerate with `--list` and run per test.
    pub(crate) executable: PathBuf,
    /// The test target's source file or label, used as each artifact's `spec` so tests
    /// sharing a name across suites keep distinct ids.
    pub(crate) spec: String,
    /// The libtest filters its build system runs it with; listing applies them, so a test another target
    /// runs is not run twice.
    pub(crate) filters: Vec<String>,
    pub(crate) working_dir: PathBuf,
    pub(crate) environment: Environment,
    /// Where merely listing the tests may write a profile: the harness is instrumented, and without a
    /// destination LLVM drops `default_*.profraw` into the working directory.
    pub(crate) list_profile: PathBuf,
}

/// The environment a harness runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Environment {
    /// The capture's own, as `cargo test` passes it on.
    Inherited,
    /// These variables and no others, as `bazel test` sets them.
    Exactly(BTreeMap<String, OsString>),
}

impl TestHarness {
    /// Whether its arguments have it run `#[ignore]`d tests.
    fn runs_ignored_tests(&self) -> bool {
        self.filters
            .iter()
            .any(|filter| filter == "--ignored" || filter == "--include-ignored")
    }

    fn command(&self, profile: &Path) -> Command {
        let mut command = Command::new(&self.executable);
        command.current_dir(&self.working_dir);
        if let Environment::Exactly(variables) = &self.environment {
            command.env_clear().envs(variables);
        }
        command.env("LLVM_PROFILE_FILE", profile);
        command
    }

    fn output_of(&self, mut command: Command) -> Result<Output> {
        command.output().map_err(|error| {
            AnalysisError::Harness(format!("{}: {error}", self.executable.display()))
        })
    }
}

/// The tests `harness` names under its build system's arguments, parted by whether it runs them.
pub(crate) struct ListedTests {
    pub(crate) run: Vec<String>,
    /// `#[ignore]`d: `--list` names them with the others, and running one by name runs nothing and succeeds.
    pub(crate) ignored: Vec<String>,
}

pub(crate) fn tests_of(harness: &TestHarness) -> Result<ListedTests> {
    let mut run = list_tests(harness, &harness.filters)?;
    if harness.runs_ignored_tests() {
        return Ok(ListedTests {
            run,
            ignored: Vec::new(),
        });
    }
    let mut ignored_only = harness.filters.clone();
    ignored_only.push("--ignored".to_string());
    let ignored = list_tests(harness, &ignored_only)?;
    run.retain(|test| !ignored.contains(test));
    Ok(ListedTests { run, ignored })
}

/// The names of the tests `harness` lists with `filters`.
pub(crate) fn list_tests(harness: &TestHarness, filters: &[String]) -> Result<Vec<String>> {
    let mut command = harness.command(&harness.list_profile);
    command.args(filters).arg("--list");
    let output = harness.output_of(command)?;
    if !output.status.success() {
        return Err(AnalysisError::Harness(format!(
            "{} --list: {}",
            harness.executable.display(),
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::trim))
        .map(str::to_string)
        .collect())
}

/// Run one test alone, writing its profile to `profile`; returns libtest's verdict.
pub(crate) fn run_single_test(
    harness: &TestHarness,
    test_name: &str,
    profile: &Path,
) -> Result<String> {
    let mut command = harness.command(profile);
    command.args(["--exact", test_name, "--nocapture"]);
    if harness.runs_ignored_tests() {
        command.arg("--include-ignored");
    }
    let output = harness.output_of(command)?;
    Ok(if output.status.success() {
        "passed".to_string()
    } else {
        "failed".to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tddy_fs_contract::Fs;

    const CRATE: &str = "/work/packages/tddy-core";

    fn a_tree_with(files: &[&str]) -> std::sync::Arc<dyn Fs> {
        let fs = tddy_fs_testing::mem_fs();
        for file in files.iter().map(Path::new) {
            fs.create_dir_all(file.parent().expect("a file has a directory"))
                .expect("the file's directory");
            fs.write(file, b"").expect("the file");
        }
        fs
    }

    #[test]
    fn a_crate_without_a_build_file_gets_its_harnesses_from_cargo() {
        // Given
        let tree = a_tree_with(&["/work/MODULE.bazel", "/work/packages/tddy-core/Cargo.toml"]);

        // When
        let source = HarnessSource::for_crate(tree.as_ref(), Path::new(CRATE));

        // Then
        assert_eq!(source, HarnessSource::Cargo);
    }

    #[test]
    fn a_crate_with_a_build_file_in_a_bazel_workspace_gets_them_from_bazel() {
        // Given
        let tree = a_tree_with(&[
            "/work/MODULE.bazel",
            "/work/packages/tddy-core/Cargo.toml",
            "/work/packages/tddy-core/BUILD.bazel",
        ]);

        // When
        let source = HarnessSource::for_crate(tree.as_ref(), Path::new(CRATE));

        // Then
        assert_eq!(
            source,
            HarnessSource::Bazel {
                workspace: PathBuf::from("/work"),
                package: "//packages/tddy-core".to_string(),
            }
        );
    }

    #[test]
    fn a_crate_with_a_build_file_outside_any_bazel_workspace_gets_them_from_cargo() {
        // Given
        let tree = a_tree_with(&[
            "/work/packages/tddy-core/Cargo.toml",
            "/work/packages/tddy-core/BUILD.bazel",
        ]);

        // When
        let source = HarnessSource::for_crate(tree.as_ref(), Path::new(CRATE));

        // Then
        assert_eq!(source, HarnessSource::Cargo);
    }

    #[test]
    fn a_crate_at_the_top_of_its_workspace_is_the_root_package() {
        // Given
        let tree = a_tree_with(&[
            "/work/MODULE.bazel",
            "/work/BUILD.bazel",
            "/work/Cargo.toml",
        ]);

        // When
        let source = HarnessSource::for_crate(tree.as_ref(), Path::new("/work"));

        // Then
        assert_eq!(
            source,
            HarnessSource::Bazel {
                workspace: PathBuf::from("/work"),
                package: "//".to_string(),
            }
        );
    }

    #[test]
    fn the_bazel_build_instruments_only_the_crate_under_analysis() {
        // When
        let arguments = instrumented_build_arguments("//packages/tddy-core");

        // Then
        assert_eq!(arguments.first().map(String::as_str), Some("build"));
        assert!(arguments.contains(&"--config=coverage-harness".to_string()));
        assert!(
            arguments.contains(&"--instrumentation_filter=^//packages/tddy-core[/:]".to_string())
        );
        assert_eq!(
            arguments.last().map(String::as_str),
            Some("//packages/tddy-core:all")
        );
    }

    #[test]
    fn a_package_name_is_matched_literally_by_the_instrumentation_filter() {
        // When
        let arguments = instrumented_build_arguments("//third_party/c++.lib");

        // Then
        assert!(arguments
            .contains(&r"--instrumentation_filter=^//third_party/c\+\+\.lib[/:]".to_string()));
    }

    #[test]
    fn harness_paths_are_read_from_the_query_in_order() {
        // Given
        let printed = "bazel-out/k8/bin/packages/tddy-core/tddy-core-unit\n\
                       bazel-out/k8/bin/packages/tddy-core/test-fs_port\n";

        // When
        let harnesses =
            harnesses_from_query("//packages/tddy-core", Path::new("/execroot"), printed)
                .expect("two harnesses");

        // Then
        assert_eq!(
            harnesses,
            vec![
                PathBuf::from("/execroot/bazel-out/k8/bin/packages/tddy-core/tddy-core-unit"),
                PathBuf::from("/execroot/bazel-out/k8/bin/packages/tddy-core/test-fs_port"),
            ]
        );
    }

    #[test]
    fn a_harness_lists_and_runs_its_tests_from_its_working_directory() {
        // Given a harness that names its one test after the directory it starts in
        let directory = tempfile::tempdir().expect("a directory");
        let package = directory.path().join("the-package");
        std::fs::create_dir(&package).expect("the package");
        let executable = directory.path().join("harness");
        tddy_sandbox_fixtures::executable_script::write_executable_script(
            &executable,
            "#!/bin/sh\ncase \"$*\" in *--list*) echo \"$(basename \"$PWD\"): test\" ;; \
             *) test \"$(basename \"$PWD\")\" = the-package ;; esac\n",
        );
        let harness = TestHarness {
            executable,
            spec: "harness".to_string(),
            filters: Vec::new(),
            working_dir: package,
            environment: Environment::Exactly(BTreeMap::from([(
                "PATH".to_string(),
                "/bin:/usr/bin".into(),
            )])),
            list_profile: directory.path().join("list.profraw"),
        };

        // When
        let listed = list_tests(&harness, &[]).expect("listed");
        let status =
            run_single_test(&harness, "any", &directory.path().join("run.profraw")).expect("run");

        // Then
        assert_eq!(listed, ["the-package"]);
        assert_eq!(status, "passed");
    }

    #[test]
    fn a_package_with_no_test_target_is_an_error_that_names_it() {
        // When
        let refused = harnesses_from_query("//packages/tddy-core", Path::new("/execroot"), "\n")
            .expect_err("nothing to capture");

        // Then
        assert!(
            refused.to_string().contains("//packages/tddy-core"),
            "{refused}"
        );
    }
}
