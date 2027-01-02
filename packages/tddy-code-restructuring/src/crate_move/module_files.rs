//! The files a module spans: its own, and every file its `mod` declarations lead to below it.
//!
//! A Rust 2018 module `a` is `a.rs` or `a/mod.rs`, and the files of its children sit in the
//! directory `a/` either way. A child declared with `#[path = "…"]` is read where the attribute
//! says, relative to the declaring file's own directory, as rustc resolves it, and the files of its
//! own children are beside it, whatever it is called. Moving the module
//! means moving all of them, which is the part a move of the module's own file alone leaves
//! behind. Read from the text of the tree (through the workspace, so an earlier operation's
//! pending edits are seen), with no server.

use std::path::{Path, PathBuf};

use super::malformed;
use super::source_scan::{items_of_module, ChildModule};
use crate::registry::Workspace;

use super::Result;

/// The directory the children of the module whose file is `file` live in.
///
/// A crate root and a `mod.rs` own the directory they are in; any other file `a.rs` owns `a/`.
pub(crate) fn children_directory(file: &str) -> PathBuf {
    let path = Path::new(file);
    let directory = path.parent().unwrap_or_else(|| Path::new(""));
    match path.file_stem().and_then(|stem| stem.to_str()) {
        Some("lib" | "main" | "mod") | None => directory.to_path_buf(),
        Some(stem) => directory.join(stem),
    }
}

/// Where `mod name;` declared in a module whose children live in `directory` is on disk: the file
/// that exists of `<name>.rs` and `<name>/mod.rs`, with its text.
pub(crate) fn file_of_child(
    workspace: &Workspace<'_>,
    directory: &Path,
    name: &str,
) -> Option<(String, String)> {
    [
        directory.join(format!("{name}.rs")),
        directory.join(name).join("mod.rs"),
    ]
    .iter()
    .find_map(|candidate| {
        let relative = candidate.to_string_lossy().to_string();
        workspace.read(&relative).ok().map(|text| (relative, text))
    })
}

/// `file` and every file of the modules below it, in the order a walk of the declarations meets
/// them. Inline modules are followed too: `mod a { mod b; }` leads to `<directory>/a/b.rs`.
///
/// Refused when a declaration leads to no file, which is a tree that does not compile as it stands
/// and so has nothing sound to move.
pub(crate) fn files_of(workspace: &Workspace<'_>, file: &str) -> Result<Vec<String>> {
    with_those_below(workspace, file.to_string(), &workspace.read(file)?, false)
}

/// The file of `child`, which a crate root in `directory` declares, and every file of the modules below
/// it.
///
/// # Errors
///
/// Refuses when a declaration leads to no file.
pub(crate) fn files_declared_in_a_root(
    workspace: &Workspace<'_>,
    directory: &Path,
    child: &ChildModule,
) -> Result<Vec<String>> {
    let (file, text) = declared_file(workspace, directory, directory, child)?;
    with_those_below(workspace, file, &text, child.path.is_some())
}

/// The files [`files_declared_in_a_root`] finds for a declaration that places `file` with `#[path]`.
///
/// # Errors
///
/// Refuses when a declaration leads to no file.
pub(crate) fn files_once_placed(workspace: &Workspace<'_>, file: &str) -> Result<Vec<String>> {
    with_those_below(workspace, file.to_string(), &workspace.read(file)?, true)
}

/// `file`, which reads `text`, and every file below it.
fn with_those_below(
    workspace: &Workspace<'_>,
    file: String,
    text: &str,
    is_placed: bool,
) -> Result<Vec<String>> {
    let (directory, own) = (directory_below(&file, is_placed), own_directory(&file));
    let mut files = vec![file];
    below(workspace, text, 0..text.len(), &directory, &own, &mut files)?;
    Ok(files)
}

/// The directory the children of the module in `file` live in: beside a file a `#[path]` attribute
/// places, which rustc reads as it reads a `mod.rs`, and [`children_directory`] otherwise.
fn directory_below(file: &str, is_placed: bool) -> PathBuf {
    match is_placed {
        true => own_directory(file),
        false => children_directory(file),
    }
}

/// The directory the file that declares a module lives in, which a `#[path = "…"]` attribute on
/// that declaration resolves against — the declaring file's own directory, not its children's.
fn own_directory(file: &str) -> PathBuf {
    Path::new(file)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .to_path_buf()
}

fn below(
    workspace: &Workspace<'_>,
    text: &str,
    scope: std::ops::Range<usize>,
    directory: &Path,
    declaring_directory: &Path,
    files: &mut Vec<String>,
) -> Result<()> {
    for child in items_of_module(&text[scope.clone()]).children {
        if let Some(body) = child.body {
            let inside = scope.start + body.start..scope.start + body.end;
            // An inline module's own directory is its children's: rustc resolves a `#[path]`
            // inside it against the directory the inline module would be a `mod.rs` of.
            let inline = directory.join(&child.name);
            below(workspace, text, inside, &inline, &inline, files)?;
            continue;
        }
        let (file, child_text) = declared_file(workspace, directory, declaring_directory, &child)?;
        let child_directory = directory_below(&file, child.path.is_some());
        let child_declaring_directory = own_directory(&file);
        files.push(file);
        below(
            workspace,
            &child_text,
            0..child_text.len(),
            &child_directory,
            &child_declaring_directory,
            files,
        )?;
    }
    Ok(())
}

/// Where a child module declared in a module whose children live in `directory`, by a file whose
/// own directory is `own_directory`, is on disk, with its text: the file a `#[path]` attribute on
/// the declaration names, relative to the declaring file's directory as rustc resolves it, or the
/// one the module's name leads to beside its siblings.
fn declared_file(
    workspace: &Workspace<'_>,
    directory: &Path,
    own_directory: &Path,
    child: &ChildModule,
) -> Result<(String, String)> {
    match child.path.as_deref() {
        Some(value) => {
            let candidate = own_directory.join(value);
            let relative = candidate.to_string_lossy().to_string();
            workspace.read(&relative).map(|text| (relative, text)).map_err(|_| {
                malformed(format!(
                    "`mod {};` is placed with `#[path = \"{value}\"]`, which leads to no file in {}",
                    child.name,
                    own_directory.display()
                ))
            })
        }
        None => file_of_child(workspace, directory, &child.name).ok_or_else(|| {
            malformed(format!(
                "`mod {};` leads to neither `{}.rs` nor `{}/mod.rs` in {}",
                child.name,
                child.name,
                child.name,
                directory.display()
            ))
        }),
    }
}

/// One file of a moved module, and where it lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MovedFile {
    pub(crate) from: String,
    pub(crate) to: String,
    /// The modules between the moved module and this file, outermost first; empty for the
    /// module's own file.
    pub(crate) below: Vec<String>,
}

/// The files of the module `name` (`files` as [`files_of`] found them, the module's own first),
/// moved from the children directory `old` of the module's parent to `new`: each keeps its place
/// relative to the module.
///
/// The one relocation rule: a cross-crate move lands its module under the destination's `src/`, a
/// same-crate reparent under the new parent's directory.
pub(crate) fn relocated(old: &Path, new: &Path, name: &str, files: &[String]) -> Vec<MovedFile> {
    let (old_stem, new_stem) = (old.join(name), new.join(name));
    let own_file = format!("{}.rs", old_stem.to_string_lossy());
    files
        .iter()
        .filter_map(|file| {
            if *file == own_file {
                return Some(MovedFile {
                    from: file.clone(),
                    to: format!("{}.rs", new_stem.to_string_lossy()),
                    below: Vec::new(),
                });
            }
            let inside = Path::new(file).strip_prefix(&old_stem).ok()?;
            Some(MovedFile {
                from: file.clone(),
                to: new_stem.join(inside).to_string_lossy().to_string(),
                below: module_below(inside),
            })
        })
        .collect()
}

/// The modules between the moved module and the file at `inside` (relative to its directory).
fn module_below(inside: &Path) -> Vec<String> {
    let mut modules: Vec<String> = inside
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect();
    let file = modules.pop().unwrap_or_default();
    if file != "mod.rs" {
        modules.push(file.trim_end_matches(".rs").to_string());
    }
    modules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Overlay;

    /// A tree under a temporary root holding `files`.
    fn a_tree_holding(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let absolute = root.path().join(path);
            std::fs::create_dir_all(absolute.parent().unwrap()).unwrap();
            std::fs::write(absolute, text).unwrap();
        }
        root
    }

    fn files_below(root: &tempfile::TempDir, file: &str) -> Result<Vec<String>> {
        let overlay = Overlay::new();
        let workspace = Workspace {
            root: root.path(),
            overlay: &overlay,
            fs: &tddy_fs_testing::DiskFs,
        };
        files_of(&workspace, file)
    }

    #[test]
    fn gives_a_module_file_the_directory_of_its_name_and_a_root_its_own() {
        assert_eq!(children_directory("src/a.rs"), Path::new("src/a"));
        assert_eq!(children_directory("src/a/mod.rs"), Path::new("src/a"));
        assert_eq!(children_directory("src/lib.rs"), Path::new("src"));
    }

    #[test]
    fn finds_the_children_of_both_shapes_and_the_ones_below_an_inline_module() {
        let root = a_tree_holding(&[
            ("src/a.rs", "mod b;\nmod c;\nmod inline {\n    mod d;\n}\n"),
            ("src/a/b.rs", ""),
            ("src/a/c/mod.rs", "mod e;\n"),
            ("src/a/c/e.rs", ""),
            ("src/a/inline/d.rs", ""),
        ]);

        assert_eq!(
            files_below(&root, "src/a.rs").unwrap(),
            [
                "src/a.rs",
                "src/a/b.rs",
                "src/a/c/mod.rs",
                "src/a/c/e.rs",
                "src/a/inline/d.rs"
            ]
        );
    }

    #[test]
    fn refuses_a_declaration_that_leads_to_no_file() {
        let root = a_tree_holding(&[("src/a.rs", "mod missing;\n")]);

        let refusal = files_below(&root, "src/a.rs").unwrap_err().to_string();

        assert!(refusal.contains("missing"), "{refusal}");
    }

    #[test]
    fn finds_a_child_placed_with_a_path_attribute_beside_its_declaring_file() {
        // Given a module whose test child is placed beside it with `#[path]`, and that child's
        // own children beside it in turn
        let root = a_tree_holding(&[
            (
                "src/a.rs",
                "#[cfg(test)]\n#[path = \"a_tests.rs\"]\nmod tests;\n",
            ),
            ("src/a_tests.rs", "mod inner;\n"),
            ("src/inner.rs", ""),
        ]);

        // When the files below `a.rs` are read
        let files = files_below(&root, "src/a.rs").unwrap();

        // Then the placed file is read where the attribute says, relative to the declaring
        // file's directory, and its own children beside it
        assert_eq!(files, ["src/a.rs", "src/a_tests.rs", "src/inner.rs"]);
    }

    #[test]
    fn refuses_a_child_whose_path_attribute_leads_to_no_file() {
        // Given a module whose child is placed where no file is
        let root = a_tree_holding(&[("src/a.rs", "#[path = \"gone.rs\"]\nmod tests;\n")]);

        // When the files below `a.rs` are read
        let refusal = files_below(&root, "src/a.rs").unwrap_err().to_string();

        // Then the refusal names the attribute and the directory it was resolved against
        assert!(
            refusal.contains("#[path = \"gone.rs\"]") && refusal.contains("src"),
            "{refusal}"
        );
    }

    #[test]
    fn relocates_each_file_of_a_module_to_the_same_place_under_the_new_directory() {
        // Given the files of `a`, found under its parent's directory `crates/origin/src/x`
        let files = [
            "crates/origin/src/x/a.rs".to_string(),
            "crates/origin/src/x/a/b.rs".to_string(),
            "crates/origin/src/x/a/c/mod.rs".to_string(),
        ];

        // When they are relocated under the destination's `src/`
        let moved = relocated(
            Path::new("crates/origin/src/x"),
            Path::new("crates/destination/src"),
            "a",
            &files,
        );

        // Then each keeps its place relative to `a`, and knows the modules above it
        assert_eq!(
            moved,
            [
                MovedFile {
                    from: files[0].clone(),
                    to: "crates/destination/src/a.rs".to_string(),
                    below: vec![],
                },
                MovedFile {
                    from: files[1].clone(),
                    to: "crates/destination/src/a/b.rs".to_string(),
                    below: vec!["b".to_string()],
                },
                MovedFile {
                    from: files[2].clone(),
                    to: "crates/destination/src/a/c/mod.rs".to_string(),
                    below: vec!["c".to_string()],
                },
            ]
        );
    }
}
