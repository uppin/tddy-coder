//! The module files a moved test binary declares: `mod support;`, backed by `tests/support/mod.rs`.
//!
//! Other suites of the crate it leaves go on declaring them, so they stay where they are, and the moved
//! file places each one with `#[path]`. Copying them would leave two versions of one fixture.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::crate_move::bazel_deps::{build_file_at, crate_of, read};
use crate::crate_move::manifest_edits::{normalized, relative_from, replacement};
use crate::crate_move::module_files::{files_declared_in_a_root, files_once_placed};
use crate::crate_move::source_scan::{items_of_module, ChildModule};
use crate::crate_move::test_binary::TestBinaryMove;
use crate::crate_move::{build_file, malformed, Result};
use crate::edit::TextEdit;
use crate::registry::Workspace;
use crate::rust_build::MODULE_FILE;

/// The rule whose packages each have a `<name>-cargo-files` group holding their test files.
const CRATE_RULE: &str = "tddy_rust_crate";

/// The module files of a moved test binary.
pub(super) struct Fixtures {
    /// The edits that place each one the test declares.
    pub(super) placing: Vec<TextEdit>,
    /// Every file, those the fixtures declare themselves included, with what it reads.
    pub(super) texts: BTreeMap<String, String>,
}

impl Fixtures {
    /// Those of the test binary `moving`, which reads `text`.
    ///
    /// # Errors
    ///
    /// Refuses a declaration that leads to no file, one inside an inline module, and a file that could
    /// not find its own module files once it is placed with `#[path]`.
    pub(super) fn of(
        workspace: &Workspace<'_>,
        moving: &TestBinaryMove,
        text: &str,
    ) -> Result<Self> {
        let mut fixtures = Fixtures {
            placing: Vec::new(),
            texts: BTreeMap::new(),
        };
        let tests = format!("{}/tests", moving.origin.dir);
        for child in items_of_module(text).children {
            if let Some(body) = &child.body {
                refuse_a_file_inside(moving, &child, &text[body.clone()])?;
                continue;
            }
            let files = files_declared_in_a_root(workspace, Path::new(&tests), &child).map_err(
                |refusal| malformed(format!("`{}` cannot move: {refusal}", moving.source)),
            )?;
            if child.path.is_none() {
                refuse_one_that_loses_its_files(workspace, moving, &child, &files)?;
            }
            fixtures
                .placing
                .push(placed(moving, text, &child, &files[0]));
            for file in files {
                let file = normalized(&file);
                let read = workspace.read(&file)?;
                fixtures.texts.insert(file, read);
            }
        }
        Ok(fixtures)
    }

    /// The groups of files the destination's build file lists, so that Bazel gives its tests the fixtures
    /// of other packages. None in a workspace that does not build with Bazel.
    ///
    /// # Errors
    ///
    /// Refuses a fixture of a package that has no such group.
    pub(super) fn groups(
        &self,
        workspace: &Workspace<'_>,
        moving: &TestBinaryMove,
    ) -> Result<BTreeSet<String>> {
        let mut groups = BTreeSet::new();
        if self.texts.is_empty() || read(workspace, MODULE_FILE)?.is_none() {
            return Ok(groups);
        }
        for file in self.texts.keys() {
            let package = crate_of(workspace, file)?.unwrap_or_default();
            if package != moving.destination.dir {
                groups.insert(group_of(workspace, &package, file)?);
            }
        }
        Ok(groups)
    }
}

/// The label of the group that holds the test files of `package`, `file` among them.
fn group_of(workspace: &Workspace<'_>, package: &str, file: &str) -> Result<String> {
    let name = build_file_at(workspace, package)?.and_then(|(_, text)| {
        build_file::calls(&text)
            .iter()
            .filter(|call| call.rule == CRATE_RULE)
            .find_map(|call| build_file::name_of(&text, call))
    });
    name.map(|name| format!("//{package}:{name}-cargo-files"))
        .ok_or_else(|| {
            malformed(format!(
                "the moved test would read `{file}` from `{package}`, whose build file has no \
                 `{CRATE_RULE}` and so no group of its test files Bazel could give another package"
            ))
        })
}

/// The edit that makes the declaration of `child` in `text` place `file`, from the directory the test
/// binary moves to.
fn placed(moving: &TestBinaryMove, text: &str, child: &ChildModule, file: &str) -> TextEdit {
    let file = normalized(file);
    let from = format!("{}/tests", moving.destination.dir);
    let path = format!("\"{}\"", relative_from(&from, &file));
    match &child.path_literal {
        Some(literal) => replacement(text, literal.clone(), &path),
        None => replacement(
            text,
            child.declared_at..child.declared_at,
            &format!("#[path = {path}]\n"),
        ),
    }
}

/// Refuse an inline module of the test binary whose `body` declares a module file.
fn refuse_a_file_inside(moving: &TestBinaryMove, outer: &ChildModule, body: &str) -> Result<()> {
    for child in items_of_module(body).children {
        match &child.body {
            Some(inner) => refuse_a_file_inside(moving, &child, &body[inner.clone()])?,
            None => {
                return Err(malformed(format!(
                "`{}` declares `mod {};` inside its inline module `{}`, where a file that stays \
                     behind cannot be placed — declare it at the top of the file",
                moving.source, child.name, outer.name
            )))
            }
        }
    }
    Ok(())
}

/// Refuse a module whose `files`, its own first, are not the ones Rust would find were it placed with
/// `#[path]`: it looks for the files of a placed module beside it.
fn refuse_one_that_loses_its_files(
    workspace: &Workspace<'_>,
    moving: &TestBinaryMove,
    child: &ChildModule,
    files: &[String],
) -> Result<()> {
    if files_once_placed(workspace, &files[0]).is_ok_and(|placed| placed == files) {
        return Ok(());
    }
    Err(malformed(format!(
        "`{}` declares `mod {name};`, and `{}` declares module files of its own. The move leaves it there \
         and places it with `#[path]`, and Rust looks for the files of a placed module beside it, not \
         under `{name}/` — make it `{name}/mod.rs`",
        moving.source,
        files[0],
        name = child.name
    )))
}
