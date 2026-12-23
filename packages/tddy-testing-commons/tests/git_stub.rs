//! Which git a test runs: the stub through `TDDY_GIT_BIN` or the workspace bin dir, never `git` on
//! `PATH` — and the transitional marker that lends a test the host git (`#bazel-rust-2` 8/19).

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use tddy_testing_commons::git_stub::{self, GIT_BIN_ENV, STUB_BIN};

const BIN_DIR_ENV: &str = "TDDY_WORKSPACE_BIN_DIR";

/// These tests change process-wide variables; one at a time.
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Sets variables for one test and puts every one back when dropped.
struct Env {
    saved: Vec<(&'static str, Option<OsString>)>,
    _lock: MutexGuard<'static, ()>,
}

impl Env {
    fn take() -> Env {
        let lock = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Env {
            saved: Vec::new(),
            _lock: lock,
        }
    }

    fn set(mut self, name: &'static str, value: impl Into<OsString>) -> Env {
        self.saved.push((name, std::env::var_os(name)));
        std::env::set_var(name, value.into());
        self
    }

    fn unset(mut self, name: &'static str) -> Env {
        self.saved.push((name, std::env::var_os(name)));
        std::env::remove_var(name);
        self
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        for (name, value) in self.saved.drain(..).rev() {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

fn an_executable(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn the_variable_names_the_program_when_it_is_set() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let stub = an_executable(dir.path(), "some-stub");
    let _env = Env::take().set(GIT_BIN_ENV, &stub);
    // When
    let program = git_stub::program();
    // Then
    assert_eq!(program, stub);
}

#[test]
fn without_the_variable_the_program_is_the_stub_in_the_workspace_bin_dir() {
    // Given
    let bin_dir = tempfile::tempdir().unwrap();
    let stub = an_executable(bin_dir.path(), STUB_BIN);
    let _env = Env::take()
        .unset(GIT_BIN_ENV)
        .set(BIN_DIR_ENV, bin_dir.path());
    // When
    let program = git_stub::program();
    // Then
    assert_eq!(program, stub);
}

#[test]
#[should_panic(expected = "cargo build -p tddy-git-stub")]
fn a_missing_stub_panics_naming_the_command_that_builds_it() {
    // Given
    let empty_bin_dir = tempfile::tempdir().unwrap();
    let _env = Env::take()
        .unset(GIT_BIN_ENV)
        .set(BIN_DIR_ENV, empty_bin_dir.path());
    // When
    let _ = git_stub::program();
}

#[test]
#[should_panic(expected = "cargo build -p tddy-git-stub")]
fn git_on_path_is_never_the_answer() {
    // Given
    let empty_bin_dir = tempfile::tempdir().unwrap();
    let path_dir = tempfile::tempdir().unwrap();
    an_executable(path_dir.path(), "git");
    let _env = Env::take()
        .unset(GIT_BIN_ENV)
        .set(BIN_DIR_ENV, empty_bin_dir.path())
        .set("PATH", path_dir.path());
    // When
    let _ = git_stub::program();
}

#[test]
fn the_command_runs_the_program() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let stub = an_executable(dir.path(), "some-stub");
    let _env = Env::take().set(GIT_BIN_ENV, &stub);
    // When
    let command = git_stub::command();
    // Then
    assert_eq!(PathBuf::from(command.get_program()), stub);
}

#[test]
fn the_marker_lends_the_host_git_found_on_path() {
    // Given
    let path_dir = tempfile::tempdir().unwrap();
    let host_git = an_executable(path_dir.path(), "git");
    let _env = Env::take()
        .set(GIT_BIN_ENV, "/the/stub")
        .set("PATH", path_dir.path());
    // When
    let marker = git_stub::host_git_until("git-stub-remotes");
    // Then
    assert_eq!(
        std::env::var_os(GIT_BIN_ENV),
        Some(host_git.into_os_string())
    );
    assert_eq!(marker.node(), "git-stub-remotes");
}

#[test]
fn dropping_the_marker_restores_the_stub() {
    // Given
    let path_dir = tempfile::tempdir().unwrap();
    an_executable(path_dir.path(), "git");
    let _env = Env::take()
        .set(GIT_BIN_ENV, "/the/stub")
        .set("PATH", path_dir.path());
    let marker = git_stub::host_git_until("git-stub-diff");
    // When
    drop(marker);
    // Then
    assert_eq!(
        std::env::var_os(GIT_BIN_ENV),
        Some(OsString::from("/the/stub"))
    );
}

#[test]
fn the_variable_is_the_one_tddy_git_exec_reads() {
    // Then
    assert_eq!(tddy_workspace_bins::git_stub::GIT_BIN_ENV, GIT_BIN_ENV);
}

#[test]
fn a_relative_variable_names_a_program_below_the_working_directory() {
    // Given
    let _env = Env::take().set(GIT_BIN_ENV, "bin/the-stub");
    // When
    let program = git_stub::program();
    // Then
    assert_eq!(
        program,
        std::env::current_dir().unwrap().join("bin/the-stub")
    );
}

#[test]
fn a_test_with_its_own_fake_git_runs_with_the_variable_unset_and_gets_the_stub_back() {
    // Given
    let _env = Env::take().set(GIT_BIN_ENV, "/the/stub");
    // When
    let guard = git_stub::path_git_for_this_test();
    let while_held = std::env::var_os(GIT_BIN_ENV);
    drop(guard);
    // Then
    assert_eq!(while_held, None);
    assert_eq!(
        std::env::var_os(GIT_BIN_ENV),
        Some(OsString::from("/the/stub"))
    );
}
