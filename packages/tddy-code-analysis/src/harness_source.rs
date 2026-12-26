//! Who builds the instrumented test harnesses a capture runs: the crate's own build system.
//!
//! A capture runs each test of a crate alone and reads its coverage profile. That needs the crate's test
//! binaries, instrumented, and nothing else from the build; this is the seam where cargo or Bazel makes them.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{AnalysisError, Result};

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
        // TODO(coverage-bazel): implement
        let _ = (fs, manifest_dir);
        todo!("choose who builds the harnesses")
    }
}

/// The arguments of the Bazel build that instruments `package` and compiles its Rust tests. Only the crate
/// under analysis is instrumented: a dependency's coverage is not in the report, and paying for it slows
/// every test of the capture.
pub fn instrumented_build_arguments(package: &str) -> Vec<String> {
    // TODO(coverage-bazel): implement
    let _ = package;
    todo!("build the instrumented harnesses")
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
    // TODO(coverage-bazel): implement
    let _ = (package, execution_root, printed);
    todo!("read the harness paths")
}

/// One instrumented libtest harness, whoever built it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestHarness {
    /// The binary to enumerate with `--list` and run per test.
    pub(crate) executable: PathBuf,
    /// The test target's source file, used as each artifact's `spec` so tests
    /// sharing a name across suites keep distinct ids.
    pub(crate) spec: String,
}

pub(crate) fn list_tests(manifest_dir: &Path, binary: &Path) -> Result<Vec<String>> {
    let output = Command::new(binary)
        .current_dir(manifest_dir)
        // The harness is instrumented, so merely listing its tests writes a
        // profile. Without a destination LLVM drops `default_*.profraw` into
        // the current directory — which is the package being analyzed.
        .env(
            "LLVM_PROFILE_FILE",
            cargo::instrumented_build_dir(&cargo::crate_name_for(manifest_dir)).join("list-%p.profraw"),
        )
        .arg("--list")
        .output()
        .map_err(|e| AnalysisError::Cargo(e.to_string()))?;
    if !output.status.success() {
        return Err(AnalysisError::Cargo(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.strip_suffix(": test").map(str::trim))
        .map(str::to_string)
        .collect())
}

pub(crate) fn run_single_test(binary: &Path, test_name: &str, profile_file: &str) -> Result<String> {
    let output = Command::new(binary)
        .env("LLVM_PROFILE_FILE", profile_file)
        .args(["--exact", test_name, "--nocapture"])
        .output()
        .map_err(|e| AnalysisError::Cargo(e.to_string()))?;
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
