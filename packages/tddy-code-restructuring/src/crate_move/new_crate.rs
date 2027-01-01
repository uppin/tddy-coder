//! A crate a cross-crate move creates, because its plan line names one with `name`.
//!
//! Scaffolding a crate used to be refused as authoring rather than moving. The facts a skeleton
//! needs are all in the repository, though: the package name is the plan's, the `version` and
//! `edition` lines are the origin's, copied as written, and the `members` entry is the one a move
//! into an unlisted crate already writes. So `move_module_to_crate` and `move_cluster_to_crate`
//! create the crate when — and only when — their line carries `name`, in the same edit as the move.
//!
//! The skeleton is resolved into first, so every edit the move makes to the new manifest and root
//! reads them as text that exists, and is then folded into one creation and one change per file.
//! An interface a move creates is made the same way; what it starts as is [`new_interface`]'s.

use crate::crate_move::destination::{declared_package_name, Destination, DestinationKind};
use crate::crate_move::manifest_edits;
use crate::edit::{FileEdit, TextEdit, WorkspaceEdit};
use crate::overlay::Overlay;
use crate::plan::RefactorOp;
use crate::registry::Workspace;
use crate::RestructureError;

use super::{interface_origin, new_interface, package_lists, Result};

/// The crate a move creates: where, and under which `[package] name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCrate {
    /// The new crate's directory, relative to the repository root — the plan's `to`.
    pub dir: String,
    /// Its `[package] name` — the plan's `name`.
    pub package: String,
}

impl NewCrate {
    /// The crate `op` creates, when it is a module crate move whose line carries `name`.
    pub(crate) fn named_by(op: &RefactorOp) -> Option<NewCrate> {
        if !op.op.moves_across_crates() {
            return None;
        }
        Some(NewCrate {
            dir: op.to.clone()?,
            package: op.name.clone()?,
        })
    }

    /// The destination this will be, without reading a manifest or a build file that does not exist
    /// yet.
    pub(crate) fn destination(&self, workspace: &Workspace<'_>) -> Result<Destination> {
        let kind = match new_interface::is_created_by(workspace, self)? {
            true => DestinationKind::Interface,
            false => DestinationKind::Crate,
        };
        Ok(Destination {
            dir: self.dir.clone(),
            package: self.package.clone(),
            extern_name: self.package.replace('-', "_"),
            kind,
        })
    }

    /// Why this crate cannot be created in `workspace`, moving code out of `origin`, if it cannot:
    /// a crate already at `dir`, a directory that is not empty, an extern name the origin or a
    /// listed member already has, or a workspace with no `members` array.
    pub(crate) fn refusal(
        &self,
        workspace: &Workspace<'_>,
        origin: &Destination,
    ) -> Result<Option<String>> {
        let dir = &self.dir;
        if new_interface::is_created_by(workspace, self)? {
            if let Some(refusal) = new_interface::refusal(workspace, self)? {
                return Ok(Some(refusal));
            }
            return Ok((!is_empty_or_missing(workspace, dir)?).then(|| not_empty(dir)));
        }
        if holds(workspace, &format!("{dir}/Cargo.toml"))? {
            return Ok(Some(format!(
                "`{dir}` is already a crate — drop `name` to move into it"
            )));
        }
        if !is_empty_or_missing(workspace, dir)? {
            return Ok(Some(not_empty(dir)));
        }

        let extern_name = self.destination(workspace)?.extern_name;
        if extern_name == origin.extern_name {
            return Ok(Some(already_the_extern_name_of(&extern_name, &origin.dir)));
        }
        let root = workspace.read("Cargo.toml")?;
        let Some(members) = manifest_edits::members_list(&root) else {
            return Ok(Some(format!(
                "the workspace lists no `members`, so cargo would not build `{}`",
                self.package
            )));
        };
        // A glob entry names no one directory, and a listed directory with no manifest holds no
        // crate that could clash: neither is this check's to read.
        for member in root[members].split('"').skip(1).step_by(2) {
            let manifest = format!("{member}/Cargo.toml");
            if !member.contains('*') && holds(workspace, &manifest)? {
                let text = workspace.read(&manifest)?;
                let held = declared_package_name(&text).map(|package| package.replace('-', "_"));
                if held.as_deref() == Some(extern_name.as_str()) {
                    return Ok(Some(already_the_extern_name_of(&extern_name, member)));
                }
            }
        }
        Ok(None)
    }

    /// The skeleton the move resolves into: `[package]` with this name and the origin's `version`
    /// and `edition` lines verbatim, an empty `src/lib.rs`, and the crate in the lists the root build
    /// file keeps.
    pub(crate) fn skeleton(
        &self,
        workspace: &Workspace<'_>,
        origin: &Destination,
    ) -> Result<Skeleton> {
        if new_interface::is_created_by(workspace, self)? {
            return new_interface::skeleton(workspace, self);
        }
        let origin_manifest = interface_origin::manifest_of(workspace, origin)?;
        let mut manifest = format!("[package]\nname = \"{}\"\n", self.package);
        for key in ["version", "edition"] {
            if let Some(line) = manifest_edits::package_line(&origin_manifest, key) {
                manifest.push_str(line);
                manifest.push('\n');
            }
        }
        let mut files = vec![
            Seeded::created(format!("{}/Cargo.toml", self.dir), manifest),
            Seeded::created(format!("{}/src/lib.rs", self.dir), String::new()),
        ];
        files.extend(package_lists::with_the_crate(workspace, self)?);
        Ok(Skeleton { files })
    }
}

/// The destination an operation moves into: the crate it creates, which has no manifest to read
/// yet, or the one `to` names, read through `workspace`'s overlay.
///
/// # Errors
///
/// Refuses as [`Destination::read_in`] does.
pub(crate) fn destination_of(
    workspace: &Workspace<'_>,
    op: &RefactorOp,
    to: &str,
) -> Result<Destination> {
    match NewCrate::named_by(op) {
        Some(creation) => creation.destination(workspace),
        None => Destination::read_in(workspace, to),
    }
}

fn not_empty(dir: &str) -> String {
    format!("`{dir}` is not empty")
}

fn already_the_extern_name_of(extern_name: &str, dir: &str) -> String {
    format!("`{extern_name}` is already the extern name of `{dir}`")
}

/// Whether `path` is a file `workspace` reads: on disk, or in its overlay.
fn holds(workspace: &Workspace<'_>, path: &str) -> Result<bool> {
    match workspace.read(path) {
        Ok(_) => Ok(true),
        Err(RestructureError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// Whether `dir` is absent or holds nothing, so creating a crate in it writes over no file.
fn is_empty_or_missing(workspace: &Workspace<'_>, dir: &str) -> Result<bool> {
    match workspace.fs.read_dir(&workspace.root.join(dir)) {
        Ok(entries) => Ok(entries.is_empty()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.into()),
    }
}

/// A file of a skeleton: one the creation makes, or one it changes.
pub(crate) struct Seeded {
    path: String,
    /// What the file reads as with the destination created, before the move writes into it.
    text: String,
    /// What it read as before, for a file that exists.
    before: Option<String>,
    /// What is done to the text once the move has written into it.
    finish: Option<Finish>,
}

/// A change made to a file after the move's own. The language server's positions are those of the file
/// on disk, so a source file it was asked about gains nothing before they are read.
type Finish = Box<dyn Fn(&str) -> String>;

impl Seeded {
    pub(crate) fn created(path: String, text: String) -> Seeded {
        Seeded {
            path,
            text,
            before: None,
            finish: None,
        }
    }

    pub(crate) fn changed(path: String, text: String, before: String) -> Seeded {
        Seeded {
            path,
            text,
            before: Some(before),
            finish: None,
        }
    }

    /// The file at `path`, which reads `text` while the move is resolved and is given to `finish` after.
    pub(crate) fn finished(
        path: String,
        text: String,
        finish: impl Fn(&str) -> String + 'static,
    ) -> Seeded {
        Seeded {
            path,
            before: Some(text.clone()),
            text,
            finish: Some(Box::new(finish)),
        }
    }

    /// The change that leaves this file reading `text`, finished.
    fn finishing(&self, text: &str) -> Option<FileEdit> {
        match &self.finish {
            Some(finish) => self.reading(&finish(text)),
            None => self.reading(text),
        }
    }

    /// The change that leaves this file reading `text`. None when it reads so already.
    fn reading(&self, text: &str) -> Option<FileEdit> {
        let before = self.before.as_deref().unwrap_or_default();
        (before != text).then(|| FileEdit::Change {
            path: self.path.clone(),
            edits: vec![the_difference(before, text)],
        })
    }
}

/// The one edit that turns `before` into `after`, over the whole lines that differ.
fn the_difference(before: &str, after: &str) -> TextEdit {
    let head: usize = before
        .split_inclusive('\n')
        .zip(after.split_inclusive('\n'))
        .take_while(|(left, right)| left == right)
        .map(|(line, _)| line.len())
        .sum();
    let tail: usize = before[head..]
        .split_inclusive('\n')
        .rev()
        .zip(after[head..].split_inclusive('\n').rev())
        .take_while(|(left, right)| left == right)
        .map(|(line, _)| line.len())
        .sum();
    manifest_edits::replacement(
        before,
        head..before.len() - tail,
        &after[head..after.len() - tail],
    )
}

/// What a destination starts as, before the move fills it: the files that make it, and those of the
/// workspace that say it is there.
pub(crate) struct Skeleton {
    pub(crate) files: Vec<Seeded>,
}

impl Skeleton {
    /// Every file as the one edit that creates the destination.
    pub(crate) fn creation(&self) -> WorkspaceEdit {
        self.written(|file| file.finishing(&file.text))
    }

    /// What the move is resolved against: [`Self::creation`] without what is done after it.
    pub(crate) fn seeding(&self) -> WorkspaceEdit {
        self.written(|file| file.reading(&file.text))
    }

    fn written(&self, change: impl Fn(&Seeded) -> Option<FileEdit>) -> WorkspaceEdit {
        let mut changes = self.creations();
        changes.extend(self.files.iter().filter_map(change));
        WorkspaceEdit { changes }
    }

    fn creations(&self) -> Vec<FileEdit> {
        self.files
            .iter()
            .filter(|file| file.before.is_none())
            .map(|file| FileEdit::Create {
                path: file.path.clone(),
            })
            .collect()
    }
}

/// The move's `changes` with every edit to a file of the skeleton folded into its text, so no path
/// gets two changes.
pub(crate) fn folded(skeleton: &Skeleton, changes: Vec<FileEdit>) -> Result<Vec<FileEdit>> {
    let mut folded = skeleton.creations();
    let mut into_seeded: Vec<Vec<TextEdit>> = skeleton.files.iter().map(|_| Vec::new()).collect();

    for change in changes {
        match change {
            FileEdit::Change { path, edits } => {
                match skeleton.files.iter().position(|file| file.path == path) {
                    Some(seeded) => into_seeded[seeded].extend(edits),
                    None => folded.push(FileEdit::Change { path, edits }),
                }
            }
            other => folded.push(other),
        }
    }

    for (file, edits) in skeleton.files.iter().zip(&into_seeded) {
        folded.extend(file.finishing(&crate::apply::edited(file.text.clone(), edits)?));
    }
    Ok(folded)
}

/// An overlay over `workspace` holding the skeleton of every crate an operation before `index`
/// creates, so a plain `check` reads operation `index` at its place in the plan.
///
/// A creation that is itself refused is left out: it is reported on its own, and seeding a
/// skeleton over a crate that exists would make every later read disagree with the tree.
pub(crate) fn created_by_earlier_operations(
    workspace: &Workspace<'_>,
    ops: &[RefactorOp],
    index: usize,
) -> Result<Overlay> {
    let mut overlay = workspace.overlay.clone();
    for creation in ops[..index]
        .iter()
        .filter_map(|op| NewCrate::named_by(op).map(|creation| (op, creation)))
    {
        let (op, creation) = creation;
        let seeded = Workspace {
            root: workspace.root,
            overlay: &overlay,
            fs: workspace.fs,
        };
        let home = super::preconditions::home_of_anchor(&seeded, &op.anchor)?;
        let origin = Destination::read_in(&seeded, &home.crate_dir)?;
        if creation.refusal(&seeded, &origin)?.is_some() {
            continue;
        }
        let skeleton = creation.skeleton(&seeded, &origin)?;
        overlay.record(workspace.fs, workspace.root, &skeleton.creation())?;
    }
    Ok(overlay)
}
