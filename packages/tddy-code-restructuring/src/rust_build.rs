//! Which build system checks a restructure: the workspace's own.
//!
//! A restructure proves itself by compiling the packages it touched. A cargo workspace is checked with
//! cargo. A workspace that builds its Rust with Bazel is checked with Bazel, and never with cargo: the two
//! resolve features and `cfg`s differently, so a pass in one says little about the other.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::Result;

/// A package a restructure touched, named the way each build system needs it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TouchedPackage {
    /// The Cargo package name: `tddy-core`.
    pub name: String,
    /// Its directory, relative to the workspace root: `packages/tddy-core`.
    pub directory: PathBuf,
}

/// The program and arguments of a compile check, run in the workspace root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckCommand {
    pub program: String,
    pub arguments: Vec<String>,
}

/// The build system a workspace compiles its Rust with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RustBuild {
    Cargo,
    Bazel,
}

impl RustBuild {
    /// The build system of the workspace at `root`: Bazel when it has a `MODULE.bazel`, cargo otherwise.
    ///
    /// # Errors
    ///
    /// Refuses a Bazel workspace where a touched package has no `BUILD.bazel`, naming the package. Checking
    /// that one with cargo instead would report a pass nobody asked for.
    pub fn of_workspace(
        fs: &dyn tddy_fs::Fs,
        root: &Path,
        touched: &BTreeSet<TouchedPackage>,
    ) -> Result<Self> {
        // TODO(restructure-bazel): implement
        let _ = (fs, root, touched);
        todo!("choose the build system of a workspace")
    }

    /// The command that compiles every target of `touched`, tests included, printing diagnostics in
    /// `message_format` (`short` or `json`) and never in colour.
    pub fn check_command(
        self,
        touched: &BTreeSet<TouchedPackage>,
        message_format: &str,
    ) -> CheckCommand {
        // TODO(restructure-bazel): implement
        let _ = (touched, message_format);
        todo!("build the check command")
    }

    /// The check as a refusal prints it, for a reader to run again.
    pub fn described_check(self, touched: &BTreeSet<TouchedPackage>) -> String {
        // TODO(restructure-bazel): implement
        let _ = touched;
        todo!("describe the check")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_fs::Fs;

    const ROOT: &str = "/work";

    /// A workspace at [`ROOT`] holding empty files at `paths`.
    fn a_workspace_with(paths: &[&str]) -> std::sync::Arc<dyn Fs> {
        let fs = tddy_fs_testing::mem_fs();
        for path in paths {
            let file = Path::new(ROOT).join(path);
            fs.create_dir_all(file.parent().expect("a file has a directory"))
                .expect("the file's directory");
            fs.write(&file, b"").expect("the file");
        }
        fs
    }

    fn touching(names: &[&str]) -> BTreeSet<TouchedPackage> {
        names
            .iter()
            .map(|name| TouchedPackage {
                name: name.to_string(),
                directory: Path::new("packages").join(name),
            })
            .collect()
    }

    #[test]
    fn a_workspace_without_a_module_file_is_checked_with_cargo() {
        // Given
        let workspace = a_workspace_with(&["Cargo.toml", "packages/tddy-core/Cargo.toml"]);

        // When
        let build = RustBuild::of_workspace(
            workspace.as_ref(),
            Path::new(ROOT),
            &touching(&["tddy-core"]),
        );

        // Then
        assert_eq!(build.expect("a cargo workspace"), RustBuild::Cargo);
    }

    #[test]
    fn a_workspace_with_a_module_file_is_checked_with_bazel() {
        // Given
        let workspace = a_workspace_with(&[
            "Cargo.toml",
            "MODULE.bazel",
            "packages/tddy-core/Cargo.toml",
            "packages/tddy-core/BUILD.bazel",
        ]);

        // When
        let build = RustBuild::of_workspace(
            workspace.as_ref(),
            Path::new(ROOT),
            &touching(&["tddy-core"]),
        );

        // Then
        assert_eq!(build.expect("a Bazel workspace"), RustBuild::Bazel);
    }

    #[test]
    fn a_bazel_workspace_whose_package_has_no_build_file_is_refused() {
        // Given
        let workspace = a_workspace_with(&[
            "Cargo.toml",
            "MODULE.bazel",
            "packages/tddy-core/Cargo.toml",
        ]);

        // When
        let refused = RustBuild::of_workspace(
            workspace.as_ref(),
            Path::new(ROOT),
            &touching(&["tddy-core"]),
        )
        .expect_err("a package Bazel cannot build");

        // Then
        assert!(refused.to_string().contains("tddy-core"), "{refused}");
    }

    #[test]
    fn cargo_checks_every_target_of_each_package_by_name() {
        // When
        let check = RustBuild::Cargo.check_command(&touching(&["tddy-core", "tddy-fs"]), "short");

        // Then
        assert_eq!(check.program, "cargo");
        assert_eq!(
            check.arguments.join(" "),
            "check --all-targets --message-format short --color never -p tddy-core -p tddy-fs"
        );
    }

    #[test]
    fn bazel_builds_every_target_of_each_package_by_directory() {
        // When
        let check = RustBuild::Bazel.check_command(&touching(&["tddy-core", "tddy-fs"]), "short");

        // Then
        assert_eq!(check.program, "bazel");
        assert_eq!(check.arguments.first().map(String::as_str), Some("build"));
        assert!(check.arguments.ends_with(&[
            "//packages/tddy-core:all".into(),
            "//packages/tddy-fs:all".into()
        ]));
    }

    #[test]
    fn bazel_prints_machine_readable_diagnostics_when_asked() {
        // When
        let check = RustBuild::Bazel.check_command(&touching(&["tddy-core"]), "json");

        // Then
        assert!(
            check
                .arguments
                .contains(&"--@rules_rust//rust/settings:error_format=json".to_string()),
            "{:?}",
            check.arguments
        );
    }

    #[test]
    fn a_refusal_names_the_command_to_run_again() {
        // Given
        let touched = touching(&["tddy-core"]);

        // Then
        assert_eq!(
            RustBuild::Cargo.described_check(&touched),
            "cargo check --all-targets -p tddy-core"
        );
        assert_eq!(
            RustBuild::Bazel.described_check(&touched),
            "bazel build //packages/tddy-core:all"
        );
    }
}
