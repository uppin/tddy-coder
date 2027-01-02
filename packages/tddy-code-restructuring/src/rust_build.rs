//! Which build system checks a restructure: the workspace's own.
//!
//! A restructure proves itself by compiling the packages it touched. A cargo workspace is checked with
//! cargo. A workspace that builds its Rust with Bazel is checked with Bazel, and never with cargo: the two
//! resolve features and `cfg`s differently, so a pass in one says little about the other.
//!
//! Under Bazel the check compiles what the workspace's `BUILD.bazel` files declare. A source a package
//! leaves out of its targets (an excluded test) is not compiled by it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::{RestructureError, Result};

/// The file that makes a directory the root of a Bazel workspace.
pub(crate) const MODULE_FILE: &str = "MODULE.bazel";

/// The names a Bazel package's build file can have, the one Bazel prefers first.
pub(crate) const BUILD_FILES: [&str; 2] = ["BUILD.bazel", "BUILD"];

/// rules_rust's switches for diagnostics: the format rustc prints them in, and a `<output>.rustc-output`
/// file of them beside every compiled output. The file is part of the action's outputs, so it is there for
/// an action Bazel did not run again as much as for one it did.
const ERROR_FORMAT: &str = "--@rules_rust//rust/settings:error_format=";
const WRITE_DIAGNOSTICS: &str = "--@rules_rust//rust/settings:rustc_output_diagnostics=true";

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
        fs: &dyn tddy_fs_contract::Fs,
        root: &Path,
        touched: &BTreeSet<TouchedPackage>,
    ) -> Result<Self> {
        if !is_file(fs, &root.join(MODULE_FILE)) {
            return Ok(Self::Cargo);
        }
        let unbuilt: Vec<String> = touched
            .iter()
            .filter(|package| build_file_in(fs, &root.join(&package.directory)).is_none())
            .map(|package| format!("`{}` ({})", package.name, package.directory.display()))
            .collect();
        if unbuilt.is_empty() {
            return Ok(Self::Bazel);
        }
        Err(RestructureError::BuildUnavailable(format!(
            "this workspace builds with Bazel (it has a {MODULE_FILE}), and no BUILD.bazel declares {}, \
             so Bazel cannot check it. Add one — cargo is not used instead",
            unbuilt.join(", ")
        )))
    }

    /// The command that compiles every target of `touched`, tests included, printing diagnostics in
    /// `message_format` (`short` or `json`) and never in colour.
    pub fn check_command(
        self,
        touched: &BTreeSet<TouchedPackage>,
        message_format: &str,
    ) -> CheckCommand {
        let (program, mut arguments) = match self {
            Self::Cargo => (
                "cargo",
                words([
                    "check",
                    "--all-targets",
                    "--message-format",
                    message_format,
                    "--color",
                    "never",
                ]),
            ),
            Self::Bazel => {
                let mut arguments = words(["build", "--keep_going", "--color=no", "--curses=no"]);
                // A failed compile's diagnostics come on Bazel's stderr, which it cuts at 1 MiB.
                arguments.push("--experimental_ui_max_stdouterr_bytes=-1".to_string());
                arguments.extend(diagnostic_flags(message_format));
                arguments.push("--output_groups=rustc_output".to_string());
                // Bazel deletes an output it takes from a cache and leaves it there. Macro libraries
                // are among them, and rust-analyzer loads those from disk.
                arguments.push("--remote_download_outputs=all".to_string());
                ("bazel", arguments)
            }
        };
        arguments.extend(self.selected(touched));
        CheckCommand {
            program: program.to_string(),
            arguments,
        }
    }

    /// The check as a refusal prints it, for a reader to run again.
    pub fn described_check(self, touched: &BTreeSet<TouchedPackage>) -> String {
        let command = match self {
            Self::Cargo => "cargo check --all-targets",
            Self::Bazel => "bazel build",
        };
        format!("{command} {}", self.selected(touched).join(" "))
    }

    /// The arguments that name `touched`: `-p <package>` for cargo, `//<directory>/...` for Bazel.
    fn selected(self, touched: &BTreeSet<TouchedPackage>) -> Vec<String> {
        match self {
            Self::Cargo => touched
                .iter()
                .flat_map(|package| ["-p".to_string(), package.name.clone()])
                .collect(),
            Self::Bazel => bazel_patterns(touched),
        }
    }
}

/// `//<directory>/...` for each of `touched`: every target of the package, tests included, and of the
/// Bazel packages inside it — a contract's `api/` is one, with the same crate's sources.
pub(crate) fn bazel_patterns(touched: &BTreeSet<TouchedPackage>) -> Vec<String> {
    touched
        .iter()
        .map(|package| {
            let directory: Vec<_> = package
                .directory
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect();
            match directory.join("/") {
                root if root.is_empty() => "//...".to_string(),
                directory => format!("//{directory}/..."),
            }
        })
        .collect()
}

/// The flags that make a build report its diagnostics in `message_format`. Every Bazel command of a
/// check carries them, so that a query describes the actions the build ran.
pub(crate) fn diagnostic_flags(message_format: &str) -> [String; 2] {
    [
        format!("{ERROR_FORMAT}{message_format}"),
        WRITE_DIAGNOSTICS.to_string(),
    ]
}

/// The build file of the Bazel package at `directory`, when it is one.
pub(crate) fn build_file_in(fs: &dyn tddy_fs_contract::Fs, directory: &Path) -> Option<PathBuf> {
    BUILD_FILES
        .iter()
        .map(|name| directory.join(name))
        .find(|file| is_file(fs, file))
}

pub(crate) fn is_file(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> bool {
    fs.metadata_follow(path)
        .is_ok_and(|metadata| metadata.kind == tddy_fs_contract::FsKind::File)
}

fn words<const N: usize>(words: [&str; N]) -> Vec<String> {
    words.map(str::to_string).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_fs_contract::Fs;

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
            "//packages/tddy-core/...".into(),
            "//packages/tddy-fs/...".into()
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
    fn bazel_leaves_every_output_of_its_check_on_disk() {
        // When
        let check = RustBuild::Bazel.check_command(&touching(&["tddy-core"]), "json");

        // Then what it takes from a cache is downloaded, over files rust-analyzer may have loaded
        assert!(
            check
                .arguments
                .contains(&"--remote_download_outputs=all".to_string()),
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
            "bazel build //packages/tddy-core/..."
        );
    }
}
