//! Which git executable runs, for each value of `TDDY_GIT_BIN` (`#bazel-rust-2` 3/19).

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tddy_git_exec::{git_command, git_program, resolve_git_program, GitProgramError, GIT_BIN_ENV};

fn an_executable_named(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn a_plain_file_named(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, "not a program\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    path
}

#[test]
fn with_the_variable_unset_the_program_is_git_on_path() {
    // Given
    let start_dir = tempfile::tempdir().unwrap();
    // When
    let program = resolve_git_program(None, start_dir.path());
    // Then
    assert_eq!(program, Ok(PathBuf::from("git")));
}

#[test]
fn an_absolute_path_to_an_executable_is_the_program() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let stub = an_executable_named(dir.path(), "git-stub");
    // When
    let program = resolve_git_program(Some(OsString::from(&stub)), Path::new("/"));
    // Then
    assert_eq!(program, Ok(stub));
}

#[test]
fn a_relative_path_is_resolved_against_the_start_directory() {
    // Given
    let start_dir = tempfile::tempdir().unwrap();
    fs::create_dir(start_dir.path().join("bin")).unwrap();
    let stub = an_executable_named(&start_dir.path().join("bin"), "git-stub");
    // When
    let program = resolve_git_program(Some(OsString::from("bin/git-stub")), start_dir.path());
    // Then
    assert_eq!(program, Ok(stub));
}

#[test]
fn a_path_where_nothing_exists_is_an_error_not_a_fall_back_to_git() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-git");
    // When
    let program = resolve_git_program(Some(OsString::from(&missing)), Path::new("/"));
    // Then
    assert_eq!(program, Err(GitProgramError::Missing { path: missing }));
}

#[test]
fn a_file_without_an_execute_bit_is_refused() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let plain = a_plain_file_named(dir.path(), "git");
    // When
    let program = resolve_git_program(Some(OsString::from(&plain)), Path::new("/"));
    // Then
    assert_eq!(program, Err(GitProgramError::NotExecutable { path: plain }));
}

#[test]
fn a_directory_is_refused() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    // When
    let program = resolve_git_program(Some(OsString::from(dir.path())), Path::new("/"));
    // Then
    assert_eq!(
        program,
        Err(GitProgramError::NotExecutable {
            path: dir.path().to_path_buf()
        })
    );
}

#[test]
fn the_error_names_the_variable_and_the_path() {
    // Given
    let error = GitProgramError::Missing {
        path: PathBuf::from("/nowhere/git"),
    };
    // When
    let message = error.to_string();
    // Then
    assert!(
        message.starts_with(&format!("{GIT_BIN_ENV}=/nowhere/git")),
        "message was: {message}"
    );
}

#[test]
fn the_command_runs_the_program_this_process_resolved() {
    // Given
    let program = git_program().unwrap();
    // When
    let command = git_command().unwrap();
    // Then
    assert_eq!(PathBuf::from(command.get_program()), program.path());
}
