//! In a Bazel workspace, the dependencies a cross-crate move writes into manifests are declared in the
//! packages' `BUILD.bazel` files too, in the same edit.
//!
//! The manifests are what the move decides; this pass only mirrors them. What an edit adds to a
//! `[dependencies]` table is added to `deps` (`proc_macro_deps` for a proc macro), to
//! `[dev-dependencies]` to `dev_deps`, and to `[build-dependencies]` to `build_deps`. A workspace
//! crate is named by its label; a registry crate by the label the crate the code left lists for it,
//! and by nothing when it lists none, because the build derives it from the manifest
//! (`all_crate_deps`). A crate the move creates gets a `BUILD.bazel` calling the rule the origin's
//! calls. An interface is in no manifest: a move hands those it carries beside the edit
//! (`contract_crates`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::build_file::{self, Call};
use super::contract_crates::CarriedInterfaces;
use super::destination::declared_package_name;
use super::manifest_edits::{self, declared_path, normalized};
use super::{interface_origin, malformed, Result};
use crate::edit::{FileEdit, WorkspaceEdit};
use crate::registry::Workspace;
use crate::rust_build::{BUILD_FILES, MODULE_FILE};
use crate::RestructureError;

/// The manifest table a dependency is declared in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Table {
    Dependencies,
    Dev,
    Build,
}

/// One dependency line a manifest gained.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Added {
    pub(super) table: Table,
    pub(super) name: String,
    pub(super) line: String,
}

/// `edit`, with every dependency it adds to a manifest, and the interfaces `carried`, declared in that
/// package's build file. A workspace that does not build with Bazel is left as it is.
///
/// # Errors
///
/// Refuses, before anything is written, a package or a dependency Bazel would not build: one with no
/// `BUILD.bazel`, or a build file with no rule to declare the dependency in.
pub(crate) fn declared(
    workspace: &Workspace<'_>,
    edit: WorkspaceEdit,
    carried: &CarriedInterfaces,
) -> Result<WorkspaceEdit> {
    if read(workspace, MODULE_FILE)?.is_none() {
        return Ok(edit);
    }
    let manifests = Manifests::of(workspace, &edit, &carried.directory)?;
    let mut build_files = BTreeMap::new();
    for (directory, manifest) in &manifests.after {
        let before = manifests.before.get(directory).map(String::as_str);
        let mut declarations = carried.for_package(directory);
        for dependency in added_to(before.unwrap_or_default(), manifest) {
            let declared = declaration_of(workspace, &manifests, directory, &dependency)?;
            declarations.extend(declared);
        }
        if declarations.is_empty() && before.is_some() {
            continue;
        }
        let file = BuildFile::of(workspace, &manifests, directory, manifest, before.is_none())?;
        let text = file.declaring(&declarations)?;
        build_files.insert(file.path, (file.before, text));
    }
    let label = || label_of(workspace, &manifests, &carried.directory);
    build_files.extend(interface_origin::naming_the_destination(
        workspace, carried, label,
    )?);
    Ok(with_build_files(edit, build_files))
}

/// The contents of `path`, `None` when there is no such file.
pub(super) fn read(workspace: &Workspace<'_>, path: &str) -> Result<Option<String>> {
    match workspace.read(path) {
        Ok(text) => Ok(Some(text)),
        Err(RestructureError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

pub(super) fn joined(directory: &str, file: &str) -> String {
    if directory.is_empty() {
        file.to_string()
    } else {
        format!("{directory}/{file}")
    }
}

/// The manifests of the destination and of what `edit` changes, by directory, before and after it.
#[derive(Default)]
pub(super) struct Manifests {
    before: BTreeMap<String, String>,
    after: BTreeMap<String, String>,
    /// The directories of the crates files are moved out of.
    origins: BTreeSet<String>,
}

impl Manifests {
    fn of(workspace: &Workspace<'_>, edit: &WorkspaceEdit, destination: &str) -> Result<Self> {
        let created: BTreeSet<&str> = edit
            .changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Create { path } => Some(path.as_str()),
                _ => None,
            })
            .collect();
        let mut manifests = Manifests::default();
        for change in &edit.changes {
            match change {
                FileEdit::Change { path, edits } => {
                    let Some(directory) = path.strip_suffix("Cargo.toml") else {
                        continue;
                    };
                    let directory = directory.trim_end_matches('/').to_string();
                    let before = match created.contains(path.as_str()) {
                        true => None,
                        false => read(workspace, path)?,
                    };
                    let after = crate::apply::edited(before.clone().unwrap_or_default(), edits)?;
                    if let Some(before) = before {
                        manifests.before.insert(directory.clone(), before);
                    }
                    manifests.after.insert(directory, after);
                }
                FileEdit::Rename { from, .. } => {
                    manifests.origins.extend(crate_of(workspace, from)?);
                }
                FileEdit::Create { .. } => {}
            }
        }
        if !manifests.after.contains_key(destination) {
            if let Some(text) = read(workspace, &joined(destination, "Cargo.toml"))? {
                manifests
                    .before
                    .insert(destination.to_string(), text.clone());
                manifests.after.insert(destination.to_string(), text);
            }
        }
        // A workspace root that is no package declares no dependency of its own.
        manifests
            .after
            .retain(|_, manifest| declared_package_name(manifest).is_some());
        Ok(manifests)
    }

    /// The manifest of the crate at `directory`, as the edit leaves it.
    fn of_crate(&self, workspace: &Workspace<'_>, directory: &str) -> Result<Option<String>> {
        match self.after.get(directory) {
            Some(manifest) => Ok(Some(manifest.clone())),
            None => read(workspace, &joined(directory, "Cargo.toml")),
        }
    }
}

/// What a move whose `edit` changes a manifest leaves to do: in a Bazel workspace the move does not write
/// the lock file, and only a build after it may.
///
/// # Errors
///
/// Refuses when the workspace's module file is there and cannot be read.
pub(super) fn lock_file_note(
    workspace: &Workspace<'_>,
    edit: &WorkspaceEdit,
) -> Result<Option<String>> {
    let changed: Vec<String> = edit
        .changes
        .iter()
        .filter_map(|change| match change {
            FileEdit::Change { path, edits } if !edits.is_empty() => Some(path),
            _ => None,
        })
        .filter(|path| Path::new(path).ends_with("Cargo.toml"))
        .map(|path| format!("`{path}`"))
        .collect();
    if changed.is_empty() || read(workspace, MODULE_FILE)?.is_none() {
        return Ok(None);
    }
    Ok(Some(format!(
        "the move changes {} and does not write `Cargo.lock`, though a build that checks the apply may: run \
         `//:crates_repin` once the plan is applied, and commit the lock file with the move",
        changed.join(", ")
    )))
}

/// The directory of the nearest package manifest above `file`.
pub(super) fn crate_of(workspace: &Workspace<'_>, file: &str) -> Result<Option<String>> {
    let mut directory = Path::new(file);
    while let Some(parent) = directory.parent() {
        directory = parent;
        let at = directory.to_string_lossy().into_owned();
        let manifest = read(workspace, &joined(&at, "Cargo.toml"))?;
        if manifest.is_some_and(|text| declared_package_name(&text).is_some()) {
            return Ok(Some(at));
        }
    }
    Ok(None)
}

/// The dependency lines of `manifest`, by the table each is in. A table for one target counts as the
/// table it is a case of.
pub(super) fn dependencies_of(manifest: &str) -> BTreeSet<Added> {
    let mut table = None;
    let mut found = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_end_matches(']');
            table = match header.rsplit('.').next().unwrap_or_default() {
                "dependencies" => Some(Table::Dependencies),
                "dev-dependencies" => Some(Table::Dev),
                "build-dependencies" => Some(Table::Build),
                _ => None,
            };
            continue;
        }
        let Some((key, _)) = line.split_once('=').filter(|_| !line.starts_with('#')) else {
            continue;
        };
        if let Some(table) = table {
            found.insert(Added {
                table,
                name: key.trim().split('.').next().unwrap_or_default().to_string(),
                line: line.to_string(),
            });
        }
    }
    found
}

/// What `after` declares that `before` did not: a changed line for a declared crate is not one.
fn added_to(before: &str, after: &str) -> Vec<Added> {
    let held: BTreeSet<(Table, String)> = dependencies_of(before)
        .into_iter()
        .map(|dependency| (dependency.table, dependency.name))
        .collect();
    dependencies_of(after)
        .into_iter()
        .filter(|dependency| !held.contains(&(dependency.table, dependency.name.clone())))
        .collect()
}

/// The build file of one package, as it is found or as it is created.
pub(super) struct BuildFile {
    pub(super) path: String,
    /// `None` when the edit creates the file.
    pub(super) before: Option<String>,
    text: String,
}

impl BuildFile {
    pub(super) fn of(
        workspace: &Workspace<'_>,
        manifests: &Manifests,
        directory: &str,
        manifest: &str,
        created: bool,
    ) -> Result<Self> {
        if let Some((path, text)) = build_file_at(workspace, directory)? {
            return Ok(BuildFile {
                path,
                before: Some(text.clone()),
                text,
            });
        }
        if !created {
            return Err(malformed(format!(
                "this workspace builds with Bazel and `{directory}` has no BUILD.bazel, so the \
                 dependencies the move adds to it cannot be declared"
            )));
        }
        let package = declared_package_name(manifest).unwrap_or_default();
        Ok(BuildFile {
            path: joined(directory, BUILD_FILES[0]),
            before: None,
            text: a_new_build_file(workspace, manifests, package)?,
        })
    }

    /// This file's text with each label of `declarations` in the attribute beside it.
    pub(super) fn declaring(&self, declarations: &[(&'static str, String)]) -> Result<String> {
        let mut text = self.text.clone();
        for (attribute, label) in declarations {
            let targets = declaring_calls(&text, attribute);
            if targets.is_empty() {
                return Err(malformed(format!(
                    "{} has no rule to declare `{label}` in: add it to the package's Bazel targets \
                     by hand after moving, or give the package a crate rule",
                    self.path
                )));
            }
            for (index, attribute) in targets {
                text =
                    build_file::with_labels(&text, index, attribute, std::slice::from_ref(label));
            }
        }
        Ok(text)
    }
}

/// The build file of the package at `directory`, with its path.
pub(super) fn build_file_at(
    workspace: &Workspace<'_>,
    directory: &str,
) -> Result<Option<(String, String)>> {
    for name in BUILD_FILES {
        let path = joined(directory, name);
        if let Some(text) = read(workspace, &path)? {
            return Ok(Some((path, text)));
        }
    }
    Ok(None)
}

/// Whether `call` is the rule that declares a package's crate: a rule or macro of the Rust rules that
/// is neither a test nor a contract part.
fn declares_a_crate(call: &Call) -> bool {
    call.rule.contains("rust")
        && !["test", "api", "build_script", "toolchain", "doc"]
            .iter()
            .any(|other| call.rule.contains(other))
}

/// The calls of `text` that take a label of `attribute`, with the attribute each takes it in. A crate
/// macro takes what its tests and build script need itself; of the plain rules, `rust_test` and
/// `cargo_build_script` do.
pub(super) fn declaring_calls(text: &str, attribute: &'static str) -> Vec<(usize, &'static str)> {
    let calls = build_file::calls(text);
    let Some(index) = calls.iter().position(declares_a_crate) else {
        return Vec::new();
    };
    let plain = ["rust_library", "rust_binary", "rust_proc_macro"];
    let (elsewhere, named) = match attribute {
        "dev_deps" => ("rust_test", "deps"),
        "test_compile_data" => ("rust_test", "compile_data"),
        "build_deps" => ("cargo_build_script", "deps"),
        _ => return vec![(index, attribute)],
    };
    if !plain.contains(&calls[index].rule.as_str()) {
        return vec![(index, attribute)];
    }
    calls
        .iter()
        .enumerate()
        .filter(|(_, call)| call.rule == elsewhere)
        .map(|(index, _)| (index, named))
        .collect()
}

/// The attribute and label `dependency` of the package at `directory` is declared with, `None` when
/// the build derives it from the manifest by itself.
pub(super) fn declaration_of(
    workspace: &Workspace<'_>,
    manifests: &Manifests,
    directory: &str,
    dependency: &Added,
) -> Result<Option<(&'static str, String)>> {
    let attribute = match dependency.table {
        Table::Dependencies => "deps",
        Table::Dev => "dev_deps",
        Table::Build => "build_deps",
    };
    let Some(at) = directory_of_dependency(workspace, directory, dependency)? else {
        return Ok(label_in_origins(workspace, manifests, &dependency.name)?
            .map(|label| (attribute, label)));
    };
    let manifest = manifests.of_crate(workspace, &at)?.unwrap_or_default();
    let is_proc_macro = manifest
        .lines()
        .any(|line| line.replace(' ', "") == "proc-macro=true");
    let attribute = match attribute {
        "deps" if is_proc_macro => "proc_macro_deps",
        attribute => attribute,
    };
    Ok(Some((attribute, label_of(workspace, manifests, &at)?)))
}

/// The directory of the workspace crate `dependency` reaches by path, `None` for a registry crate.
fn directory_of_dependency(
    workspace: &Workspace<'_>,
    directory: &str,
    dependency: &Added,
) -> Result<Option<String>> {
    if let Some(path) = declared_path(&dependency.line) {
        return Ok(Some(normalized(&format!("{directory}/{path}"))));
    }
    if !dependency.line.contains("workspace") {
        return Ok(None);
    }
    let root = read(workspace, "Cargo.toml")?.unwrap_or_default();
    Ok(root
        .lines()
        .skip_while(|line| line.trim() != "[workspace.dependencies]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| {
            line.split_once('=')
                .is_some_and(|(key, _)| key.trim() == dependency.name)
        })
        .find_map(declared_path)
        .map(normalized))
}

/// The label of the workspace crate at `directory`: `//directory`, with the target when it is not
/// named like the directory.
fn label_of(workspace: &Workspace<'_>, manifests: &Manifests, directory: &str) -> Result<String> {
    let target = match build_file_at(workspace, directory)? {
        Some((path, text)) => {
            let found = build_file::calls(&text)
                .iter()
                .filter(|call| declares_a_crate(call))
                .find_map(|call| build_file::name_of(&text, call));
            found
                .ok_or_else(|| malformed(format!("{path} declares no crate target to depend on")))?
        }
        // A crate this move creates: its target is named like its package.
        None => manifests
            .after
            .get(directory)
            .filter(|_| !manifests.before.contains_key(directory))
            .and_then(|manifest| declared_package_name(manifest))
            .map(str::to_string)
            .ok_or_else(|| {
                malformed(format!(
                    "this workspace builds with Bazel and `{directory}` has no BUILD.bazel, so \
                     nothing can depend on it there"
                ))
            })?,
    };
    Ok(match directory.rsplit('/').next() {
        Some(last) if last == target => format!("//{directory}"),
        _ => format!("//{directory}:{target}"),
    })
}

/// The label of the registry crate `name` as a crate the code left lists it.
fn label_in_origins(
    workspace: &Workspace<'_>,
    manifests: &Manifests,
    name: &str,
) -> Result<Option<String>> {
    for origin in &manifests.origins {
        let Some((_, text)) = build_file_at(workspace, origin)? else {
            continue;
        };
        let suffix = format!(":{name}");
        let listed = build_file::calls(&text)
            .iter()
            .flat_map(|call| {
                ["deps", "dev_deps", "proc_macro_deps"]
                    .iter()
                    .flat_map(|attribute| build_file::labels_of(&text, call, attribute))
                    .collect::<Vec<_>>()
            })
            .find(|label| label.starts_with('@') && label.ends_with(&suffix));
        if listed.is_some() {
            return Ok(listed);
        }
    }
    Ok(None)
}

/// The build file of a crate the move creates: the origin's `load` of its crate rule, and a call of it
/// naming the new package.
fn a_new_build_file(
    workspace: &Workspace<'_>,
    manifests: &Manifests,
    package: &str,
) -> Result<String> {
    for origin in &manifests.origins {
        let Some((_, text)) = build_file_at(workspace, origin)? else {
            continue;
        };
        let calls = build_file::calls(&text);
        let Some(rule) = calls.iter().find(|call| declares_a_crate(call)) else {
            continue;
        };
        let rule = &rule.rule;
        let loads: String = calls
            .iter()
            .filter(|call| call.rule == "load")
            .filter(|call| build_file::strings_in(&text[call.body.clone()]).contains(rule))
            .map(|call| format!("load({})\n\n", &text[call.body.clone()]))
            .collect();
        let sources = match rule.as_str() {
            "rust_library" | "rust_proc_macro" => "    srcs = glob([\"src/**/*.rs\"]),\n",
            _ => "",
        };
        return Ok(format!(
            "{loads}{rule}(\n    name = \"{package}\",\n{sources})\n"
        ));
    }
    Err(malformed(format!(
        "this workspace builds with Bazel, and the crate the code leaves has no BUILD.bazel to model \
         `{package}`'s on"
    )))
}

/// `edit` with each build file written: changed where it differs, created where it is new.
pub(super) fn with_build_files(
    mut edit: WorkspaceEdit,
    build_files: BTreeMap<String, (Option<String>, String)>,
) -> WorkspaceEdit {
    for (path, (before, after)) in build_files {
        if before.as_deref() == Some(after.as_str()) {
            continue;
        }
        if before.is_none() {
            edit.changes
                .insert(0, FileEdit::Create { path: path.clone() });
        }
        let before = before.unwrap_or_default();
        let edits = vec![manifest_edits::replacement(
            &before,
            0..before.len(),
            &after,
        )];
        edit.changes.push(FileEdit::Change { path, edits });
    }
    edit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::TextEdit;
    use crate::overlay::Overlay;

    const ROOT: &str = "/work";

    const ORIGIN_BUILD: &str = r#"load("//bazel:rust.bzl", "tddy_rust_crate")

tddy_rust_crate(
    name = "origin",
    deps = [
        "@crates//:serde",
    ],
)
"#;

    const DESTINATION_BUILD: &str = r#"load("//bazel:rust.bzl", "tddy_rust_crate")

tddy_rust_crate(
    name = "destination",
)
"#;

    /// A Bazel workspace of the crates `origin` and `destination`, and a `shared` one whose target is
    /// not named like its directory.
    fn a_bazel_workspace() -> std::sync::Arc<dyn tddy_fs_contract::Fs> {
        let fs = tddy_fs_testing::mem_fs();
        for (path, text) in [
            ("MODULE.bazel", ""),
            ("Cargo.toml", "[workspace]\nmembers = []\n"),
            (
                "crates/origin/Cargo.toml",
                "[package]\nname = \"origin\"\n\n[dependencies]\n",
            ),
            ("crates/origin/BUILD.bazel", ORIGIN_BUILD),
            ("crates/origin/src/worker.rs", ""),
            (
                "crates/destination/Cargo.toml",
                "[package]\nname = \"destination\"\n\n[dependencies]\n",
            ),
            ("crates/destination/BUILD.bazel", DESTINATION_BUILD),
            ("crates/shared/Cargo.toml", "[package]\nname = \"shared\"\n"),
            (
                "crates/shared/BUILD.bazel",
                "tddy_rust_crate(\n    name = \"shared-contract\",\n)\n",
            ),
        ] {
            let file = Path::new(ROOT).join(path);
            fs.create_dir_all(file.parent().expect("a file has a directory"))
                .expect("the directory");
            fs.write(&file, text.as_bytes()).expect("the file");
        }
        fs
    }

    /// The edit adding `lines` at the end of the manifest of the crate at `directory`.
    fn adding_to_the_manifest(
        fs: &dyn tddy_fs_contract::Fs,
        directory: &str,
        lines: &str,
    ) -> FileEdit {
        let path = format!("{directory}/Cargo.toml");
        let text = fs
            .read_to_string(&Path::new(ROOT).join(&path))
            .expect("the manifest");
        FileEdit::Change {
            path,
            edits: vec![manifest_edits::replacement(
                &text,
                text.len()..text.len(),
                lines,
            )],
        }
    }

    /// The build file of the crate at `directory` as `changes`, planned through [`declared`] over
    /// `fs`, leave it.
    fn the_build_file_after(
        fs: &dyn tddy_fs_contract::Fs,
        changes: Vec<FileEdit>,
        directory: &str,
    ) -> String {
        let overlay = Overlay::default();
        let workspace = Workspace {
            root: Path::new(ROOT),
            overlay: &overlay,
            fs,
        };
        let edit = declared(
            &workspace,
            WorkspaceEdit { changes },
            &CarriedInterfaces::default(),
        )
        .expect("the edit is mirrored");
        let path = format!("{directory}/BUILD.bazel");
        let before = read(&workspace, &path).expect("read").unwrap_or_default();
        let edits: Vec<TextEdit> = edit
            .changes
            .iter()
            .filter_map(|change| match change {
                FileEdit::Change {
                    path: changed,
                    edits,
                } if *changed == path => Some(edits),
                _ => None,
            })
            .flatten()
            .cloned()
            .collect();
        crate::apply::edited(before, &edits).expect("the edits apply")
    }

    #[test]
    fn a_workspace_crate_added_to_a_manifest_is_declared_by_its_label() {
        // Given a move that makes the destination depend on two workspace crates
        let fs = a_bazel_workspace();
        let change = adding_to_the_manifest(
            fs.as_ref(),
            "crates/destination",
            "origin = { path = \"../origin\" }\nshared = { path = \"../shared\" }\n\n\
             [dev-dependencies]\nserde = \"1\"\n",
        );

        // When the edit is mirrored
        let build = the_build_file_after(fs.as_ref(), vec![change], "crates/destination");

        // Then both are deps, the second by the target it is not named like
        assert_eq!(
            build,
            DESTINATION_BUILD.replace(
                "    name = \"destination\",\n",
                "    name = \"destination\",\n    deps = [\n        \"//crates/origin\",\n        \
                 \"//crates/shared:shared-contract\",\n    ],\n"
            )
        );
    }

    #[test]
    fn a_registry_crate_takes_the_label_the_crate_the_code_left_lists() {
        // Given a module moved from a crate that lists serde's label, into one that gains serde
        let fs = a_bazel_workspace();
        let changes = vec![
            FileEdit::Rename {
                from: "crates/origin/src/worker.rs".to_string(),
                to: "crates/destination/src/worker.rs".to_string(),
            },
            adding_to_the_manifest(fs.as_ref(), "crates/destination", "serde = \"1\"\n"),
        ];

        // When the edit is mirrored
        let build = the_build_file_after(fs.as_ref(), changes, "crates/destination");

        // Then the label comes with it
        assert!(
            build.contains("    deps = [\n        \"@crates//:serde\",\n    ],\n"),
            "{build}"
        );
    }

    #[test]
    fn a_crate_the_move_creates_gets_a_build_file_like_the_origin_s() {
        // Given a move into a crate the edit creates
        let fs = a_bazel_workspace();
        let manifest = "[package]\nname = \"fresh-crate\"\n\n[dependencies]\n\
                        origin = { path = \"../origin\" }\n";
        let changes = vec![
            FileEdit::Create {
                path: "crates/fresh/Cargo.toml".to_string(),
            },
            FileEdit::Rename {
                from: "crates/origin/src/worker.rs".to_string(),
                to: "crates/fresh/src/worker.rs".to_string(),
            },
            FileEdit::Change {
                path: "crates/fresh/Cargo.toml".to_string(),
                edits: vec![manifest_edits::replacement("", 0..0, manifest)],
            },
        ];

        // When the edit is mirrored
        let build = the_build_file_after(fs.as_ref(), changes, "crates/fresh");

        // Then the crate is declared with the origin's rule
        assert_eq!(
            build,
            "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\n\
             tddy_rust_crate(\n    name = \"fresh-crate\",\n    deps = [\n        \
             \"//crates/origin\",\n    ],\n)\n"
        );
    }

    #[test]
    fn a_cargo_workspace_s_edit_is_left_as_it_is() {
        // Given the same move in a workspace with no MODULE.bazel
        let fs = a_bazel_workspace();
        fs.remove_file(&Path::new(ROOT).join("MODULE.bazel"))
            .expect("removed");
        let edit = WorkspaceEdit {
            changes: vec![adding_to_the_manifest(
                fs.as_ref(),
                "crates/destination",
                "origin = { path = \"../origin\" }\n",
            )],
        };
        let overlay = Overlay::default();
        let workspace = Workspace {
            root: Path::new(ROOT),
            overlay: &overlay,
            fs: fs.as_ref(),
        };

        // When the edit is mirrored
        let mirrored = declared(&workspace, edit.clone(), &CarriedInterfaces::default())
            .expect("nothing to do");

        // Then it is unchanged
        assert_eq!(mirrored, edit);
    }
}
