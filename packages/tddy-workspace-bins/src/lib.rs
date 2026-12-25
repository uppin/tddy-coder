//! The workspace binaries a test executes, found in the target directory of the test's own profile.
//!
//! A test that runs `tddy-tools` or `tddy-acp-stub` by path used to join a literal
//! `target/debug/<bin>`, which made every such suite debug-only: compiled with `--release`, it would
//! either fail ("not built") or quietly execute a stale debug binary. These functions answer
//! `target/<profile>/<bin>` for the profile the running test was built in, so the same suite runs
//! against debug binaries under `cargo test` and against release binaries under
//! `cargo test --release` or `cargo nextest run --cargo-profile release`.
//!
//! [`WORKSPACE_BIN_DIR_ENV`] overrides the directory, for a CI job that stages binaries elsewhere.
//!
//! ```toml
//! [dev-dependencies]
//! tddy-workspace-bins = { path = "../tddy-workspace-bins" }
//! ```
//!
//! ```ignore
//! let tools = tddy_workspace_bins::workspace_bin("tddy-tools");
//! ```

pub mod git_stub;
pub mod toolchain;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// When set to a non-empty value, the directory workspace binaries are taken from instead of the
/// running test's own profile directory.
pub const WORKSPACE_BIN_DIR_ENV: &str = "TDDY_WORKSPACE_BIN_DIR";

/// The profile directory (`<target>/<profile>`) the executable at `exe` was built into, or
/// `override_dir` when it is given and not empty.
///
/// - `<target>/<profile>/deps/<exe>` (a test executable) → `<target>/<profile>`
/// - `<target>/<profile>/examples/<exe>` → `<target>/<profile>`
/// - `<target>/<profile>/<exe>` (a binary) → `<target>/<profile>`
/// - `<target>/<triple>/<profile>/deps/<exe>` → `<target>/<triple>/<profile>`
pub fn bin_dir_for(exe: &Path, override_dir: Option<&OsStr>) -> PathBuf {
    if let Some(dir) = override_dir.filter(|value| !value.is_empty()) {
        return PathBuf::from(dir);
    }
    let exe_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    match exe_dir.file_name() {
        Some(parent) if parent == "deps" || parent == "examples" => {
            exe_dir.parent().unwrap_or(exe_dir).to_path_buf()
        }
        _ => exe_dir.to_path_buf(),
    }
}

/// [`bin_dir_for`] of the running executable, honouring [`WORKSPACE_BIN_DIR_ENV`].
///
/// A relative override directory (as Bazel's `test_bins` sets `TDDY_WORKSPACE_BIN_DIR` relative to
/// the runfiles root) is resolved to an absolute path so binaries looked up through
/// [`workspace_bin`] remain valid when launched in another working directory.
pub fn workspace_bin_dir() -> PathBuf {
    let exe = std::env::current_exe().expect("the running test knows its own executable");
    let dir = bin_dir_for(&exe, std::env::var_os(WORKSPACE_BIN_DIR_ENV).as_deref());
    if dir.is_absolute() {
        dir
    } else {
        PathBuf::from(absolute_program(&dir.to_string_lossy()))
    }
}

/// The workspace binary `name` in [`workspace_bin_dir`] (with the platform's executable suffix).
/// Does not check that it exists — see [`built_workspace_bin`].
pub fn workspace_bin(name: &str) -> PathBuf {
    workspace_bin_dir().join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// The binary `name` the test was built beside: `CARGO_BIN_EXE_<name>` read at run time when it is
/// set, else [`workspace_bin`]. Always absolute: Bazel sets that variable to a runfiles-relative
/// path, which a symlink to it (a stub `PATH` directory) or a child in another working directory
/// would resolve against the wrong directory — see [`absolute_program`].
pub fn bin_exe(name: &str) -> PathBuf {
    match std::env::var_os(format!("CARGO_BIN_EXE_{name}")) {
        Some(path) if !path.is_empty() => PathBuf::from(absolute_program(&path.to_string_lossy())),
        _ => workspace_bin(name),
    }
}

/// `program` as an absolute path: unchanged when it already is one, joined onto the process's working
/// directory when it is not.
///
/// A test that gives a child another working directory must hand it an absolute program path, since
/// `Command` resolves a relative one against the *child's* directory. Cargo's `env!("CARGO_BIN_EXE_<bin>")`
/// is absolute already; under Bazel it is relative to the runfiles root, where the test starts.
/// The working directory is process-wide, though, and a test may have changed it (parallel tests
/// of one binary share it), so when the working-directory join names nothing that exists and
/// Bazel set `TEST_SRCDIR`, the fallback is `<TEST_SRCDIR>/_main` — the runfiles directory the
/// value is relative to, whatever the working directory has become.
pub fn absolute_program(program: &str) -> String {
    let path = Path::new(program);
    if path.is_absolute() {
        return program.to_string();
    }
    let cwd = std::env::current_dir().expect("the running test has a working directory");
    let from_cwd = cwd.join(path);
    if from_cwd.exists() {
        return from_cwd.to_string_lossy().into_owned();
    }
    if let Some(srcdir) = std::env::var_os("TEST_SRCDIR") {
        if !srcdir.is_empty() {
            let from_runfiles = PathBuf::from(srcdir).join("_main").join(path);
            if from_runfiles.exists() {
                return from_runfiles.to_string_lossy().into_owned();
            }
        }
    }
    from_cwd.to_string_lossy().into_owned()
}

/// The example `name` in [`workspace_bin_dir`]`/examples` (with the platform's executable suffix).
pub fn workspace_example(name: &str) -> PathBuf {
    workspace_bin_dir()
        .join("examples")
        .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// [`workspace_bin`], or a panic saying `<path> is not built` and the cargo command that builds it
/// for this profile. A suite that silently skipped a missing binary would not be testing it.
pub fn built_workspace_bin(name: &str) -> PathBuf {
    let path = workspace_bin(name);
    if path.is_file() {
        return path;
    }
    let profile = path
        .parent()
        .and_then(|dir| dir.file_name())
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let release = if profile == "release" {
        " --release"
    } else {
        ""
    };
    panic!(
        "{} is not built — `cargo build{release} -p <package>` builds it for this profile",
        path.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn resolved(exe: &str) -> PathBuf {
        bin_dir_for(Path::new(exe), None)
    }

    #[test]
    fn a_test_executable_in_debug_deps_resolves_to_target_debug() {
        // When
        let dir = resolved("/work/repo/target/debug/deps/session_acceptance-3f2a9c");

        // Then
        assert_eq!(dir, PathBuf::from("/work/repo/target/debug"));
    }

    #[test]
    fn a_test_executable_in_release_deps_resolves_to_target_release() {
        // When
        let dir = resolved("/work/repo/target/release/deps/session_acceptance-3f2a9c");

        // Then
        assert_eq!(dir, PathBuf::from("/work/repo/target/release"));
    }

    #[test]
    fn a_target_triple_layout_keeps_the_triple() {
        // When
        let dir = resolved("/work/repo/target/x86_64-unknown-linux-gnu/release/deps/suite-91bc");

        // Then
        assert_eq!(
            dir,
            PathBuf::from("/work/repo/target/x86_64-unknown-linux-gnu/release")
        );
    }

    #[test]
    fn an_example_resolves_to_its_profile_directory() {
        // When
        let dir = resolved("/work/repo/target/release/examples/echo_server");

        // Then
        assert_eq!(dir, PathBuf::from("/work/repo/target/release"));
    }

    #[test]
    fn an_executable_directly_in_a_profile_directory_resolves_to_that_directory() {
        // When
        let dir = resolved("/work/repo/target/debug/tddy-daemon");

        // Then
        assert_eq!(dir, PathBuf::from("/work/repo/target/debug"));
    }

    #[test]
    fn an_override_directory_wins_over_the_executable_location() {
        // Given
        let staged = OsStr::new("/home/runner/work/release-bins");

        // When
        let dir = bin_dir_for(
            Path::new("/work/repo/target/debug/deps/suite-91bc"),
            Some(staged),
        );

        // Then
        assert_eq!(dir, PathBuf::from("/home/runner/work/release-bins"));
    }

    #[test]
    fn an_absolute_program_is_left_alone() {
        // When
        let program = absolute_program("/work/repo/target/debug/fake_lsp");

        // Then
        assert_eq!(program, "/work/repo/target/debug/fake_lsp");
    }

    #[test]
    fn a_relative_program_is_resolved_against_the_working_directory() {
        // Given
        let cwd = std::env::current_dir().expect("a working directory");

        // When
        let program = absolute_program("packages/tddy-lsp/bin-fake_lsp");

        // Then
        assert_eq!(
            PathBuf::from(program),
            cwd.join("packages/tddy-lsp/bin-fake_lsp")
        );
    }

    #[test]
    fn a_relative_program_missing_under_the_working_directory_falls_back_to_the_runfiles() {
        // Given a runfiles root holding the program under `_main`, and a value of the
        // shape Bazel hands a test (`../_main/…`) that names nothing under this process's
        // (arbitrary) working directory
        let runfiles_root =
            std::env::temp_dir().join(format!("workspace-bins-runfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&runfiles_root);
        let runfiles = runfiles_root.as_path();
        let main = runfiles.join("_main").join("packages").join("fake");
        std::fs::create_dir_all(&main).expect("main dir");
        std::fs::write(main.join("bin-fake"), "x").expect("program file");
        let previous = std::env::var_os("TEST_SRCDIR");
        std::env::set_var("TEST_SRCDIR", runfiles);

        // When
        let program = absolute_program("../_main/packages/fake/bin-fake");

        // Then
        match previous {
            Some(value) => std::env::set_var("TEST_SRCDIR", value),
            None => std::env::remove_var("TEST_SRCDIR"),
        }
        let _ = std::fs::remove_dir_all(&runfiles_root);
        assert_eq!(
            PathBuf::from(program),
            runfiles
                .join("_main")
                .join("../_main/packages/fake/bin-fake")
        );
    }

    #[test]
    fn an_empty_override_is_ignored() {
        // When
        let dir = bin_dir_for(
            Path::new("/work/repo/target/release/deps/suite-91bc"),
            Some(OsStr::new("")),
        );

        // Then
        assert_eq!(dir, PathBuf::from("/work/repo/target/release"));
    }
}
