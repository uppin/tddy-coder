//! A test binary's move as one resolution: the move itself and, in a Bazel workspace, the
//! dependencies it needs declared and what the origin's build file says of the test.
//!
//! A manifest says nothing of one test, a build file may: which tests are left out, which need a host
//! capability or data of their own, what every test of the package is run with. A move carries none
//! of it, so what names the moved test refuses the move, and what holds for all of them is noted.

use super::{bazel_deps, build_file};
use super::{malformed, resolve_test_binary_move, Result, TestBinaryMove};
use crate::edit::Resolution;
use crate::registry::Workspace;
use crate::rust_build::{build_file_in, is_file, MODULE_FILE};

/// The attributes of a `tddy_rust_crate` that hold for every test of its package.
const FOR_EVERY_TEST: [&str; 7] = [
    "test_data",
    "test_compile_data",
    "test_run_env",
    "test_bins",
    "stage_test_bins",
    "test_toolchain",
    "git_stub",
];

/// The move of `moving`, as the edit that makes it and what its reader should know of it.
///
/// # Errors
///
/// Refuses for every reason [`resolve_test_binary_move`] does and, in a Bazel workspace, a test the
/// origin's build file names, or a dependency no build file can declare.
pub(crate) fn test_binary_resolution(
    workspace: &Workspace<'_>,
    moving: &TestBinaryMove,
) -> Result<Resolution> {
    let mut notes = left_behind(workspace, moving)?;
    let edit = resolve_test_binary_move(workspace, moving)?;
    notes.extend(bazel_deps::lock_file_note(workspace, &edit)?);
    Ok(Resolution {
        notes,
        ..Resolution::of(edit)
    })
}

/// What a move of `moving` leaves in the origin's build file: refused where it names the test, and
/// otherwise the settings every test of the package has, as a note.
fn left_behind(workspace: &Workspace<'_>, moving: &TestBinaryMove) -> Result<Vec<String>> {
    let bazel_workspace = is_file(workspace.fs, &workspace.root.join(MODULE_FILE));
    let origin = workspace.root.join(&moving.origin.dir);
    let Some(file) = bazel_workspace
        .then(|| build_file_in(workspace.fs, &origin))
        .flatten()
    else {
        return Ok(Vec::new());
    };
    let shown = file
        .strip_prefix(workspace.root)
        .unwrap_or(&file)
        .display()
        .to_string();
    let text = workspace.read(&shown)?;
    let test = format!("tests/{}.rs", moving.name);
    if build_file::strings_in(&text).contains(&test) {
        return Err(malformed(format!(
            "`{shown}` names `{test}`, and a move does not carry what a build file says of one test \
             (`excluded_tests`, `nonhermetic_tests`, `per_test_data`, a target of its own): the moved \
             test would lose it, and `{shown}` would name a file that is gone. Take the mention out, \
             move, and say the same of the test in the destination's build file"
        )));
    }
    let shared: Vec<String> = FOR_EVERY_TEST
        .iter()
        .filter(|attribute| {
            build_file::calls(&text)
                .iter()
                .any(|call| build_file::has_attribute(&text, call, attribute))
        })
        .map(|attribute| format!("`{attribute}`"))
        .collect();
    if shared.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![format!(
        "`{shown}` gives every test of its package {}, which a move does not carry: check whether \
         `{}` needs them in the build file of `{}`",
        shared.join(", "),
        moving.moved_to(),
        moving.destination.dir
    )])
}
