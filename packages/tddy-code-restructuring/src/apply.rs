//! The only component that touches the filesystem.
//!
//! Renames go through `git mv` so history and blame survive a restructure; engine-authored new
//! files are `git add -N`'d before their text edits land. There is no `fs::rename` fallback — a
//! non-git worktree is a hard error.

use crate::edit::{FileEdit, Range, TextEdit, WorkspaceEdit};
use crate::spawn_record::{purpose, SpawnRecorder};
use crate::{RestructureError, Result};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Apply one operation's complete edit set to disk.
///
/// Creations are materialised first so that a text edit addressed to a file the engine just
/// invented has somewhere to land.
///
/// Renames and file creation
/// still register with git (`git mv`, `git add -N`); the file bytes move through `fs`.
pub fn apply_workspace_edit_on(
    fs: &dyn tddy_fs_contract::Fs,
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    edit: &WorkspaceEdit,
    spawns: &SpawnRecorder,
) -> Result<()> {
    for change in &edit.changes {
        if let FileEdit::Create { path } = change {
            create_tracked_file(git, fs, root, path, spawns)?;
        }
    }
    for change in &edit.changes {
        if let FileEdit::Change { path, edits } = change {
            apply_text_edits(fs, &root.join(path), edits)?;
        }
    }
    for change in &edit.changes {
        if let FileEdit::Rename { from, to } = change {
            git_move(git, fs, root, from, to, spawns)?;
        }
    }
    remove_emptied_directories(
        fs,
        root,
        edit.changes.iter().filter_map(|change| match change {
            FileEdit::Rename { from, .. } => Some(from.as_str()),
            _ => None,
        }),
    )
}

/// The sources of `edit`'s renames that git does not track, which `git mv` would refuse.
///
/// Asked before an operation writes anything, so a move of a file nobody has `git add`ed is
/// refused with the tree and the journal as the previous operation left them — rather than
/// failing at `git mv` after the operation's text edits are already on disk. A source counts as
/// tracked when git knows it (an intent-to-add or a staged rename included), when the same edit
/// creates it, or when `overlay` says an earlier operation of an unwritten run introduced it.
pub fn untracked_move_sources(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    edit: &WorkspaceEdit,
    overlay: &crate::Overlay,
    spawns: &SpawnRecorder,
) -> Result<Vec<String>> {
    let created: BTreeSet<&str> = edit
        .changes
        .iter()
        .filter_map(|change| match change {
            FileEdit::Create { path } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let sources: Vec<&str> = edit
        .changes
        .iter()
        .filter_map(|change| match change {
            FileEdit::Rename { from, .. } => Some(from.as_str()),
            _ => None,
        })
        .filter(|from| !created.contains(from) && !overlay.introduced(from))
        .collect();
    untracked_paths(git, root, &sources, spawns)
}

/// The paths of `paths` git does not track, in the order given, each named once.
///
/// One `git ls-files --error-unmatch` answers for all of them in the common case, where every one
/// is tracked; only when that fails is each asked alone, to name the ones it failed for.
pub(crate) fn untracked_paths(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    paths: &[&str],
    spawns: &SpawnRecorder,
) -> Result<Vec<String>> {
    let mut unique: Vec<&str> = Vec::new();
    for path in paths {
        if !unique.contains(path) {
            unique.push(path);
        }
    }
    if unique.is_empty() || git_tracks(git, root, &unique, spawns)? {
        return Ok(Vec::new());
    }
    let mut untracked = Vec::new();
    for path in unique {
        if !git_tracks(git, root, &[path], spawns)? {
            untracked.push(path.to_string());
        }
    }
    Ok(untracked)
}

/// `git ls-files --error-unmatch`'s own exit status for a path that matched nothing in the index —
/// an answer, not a failure of git.
const LS_FILES_UNMATCHED: i32 = 1;

/// Whether git's index holds every one of `paths` — an intent-to-add or a staged rename included.
///
/// `--literal-pathspecs`, because a path is a path here and not a pattern: a file named `a[1].rs`
/// must not be answered for by `a1.rs`.
pub(crate) fn git_tracks(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    paths: &[&str],
    spawns: &SpawnRecorder,
) -> Result<bool> {
    let mut command = spawns.command(git.path());
    command
        .args(["--literal-pathspecs", "ls-files", "--error-unmatch", "--"])
        .args(paths)
        .current_dir(root);
    let output = spawns.output(purpose::GIT, &mut command)?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(LS_FILES_UNMATCHED) => Ok(false),
        _ => Err(RestructureError::MalformedPlan(format!(
            "git ls-files --error-unmatch failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))),
    }
}

/// Confirm `root` is inside a git worktree. `git mv` is mandatory, so this is checked up front.
pub fn ensure_git_worktree(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    spawns: &SpawnRecorder,
) -> Result<()> {
    let mut command = spawns.command(git.path());
    command
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(root);
    let inside = spawns
        .output(purpose::GIT, &mut command)
        .map(|output| output.status.success())
        .unwrap_or(false);

    if inside {
        Ok(())
    } else {
        Err(RestructureError::NotAGitWorktree {
            path: root.display().to_string(),
        })
    }
}

/// SHA-256 of every path the edit touches, for the journal's pre/post records.
pub fn hash_touched_files_on(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    edit: &WorkspaceEdit,
) -> Result<BTreeMap<String, String>> {
    let mut hashes = BTreeMap::new();
    for path in touched_paths(edit) {
        hashes.insert(path.clone(), hash_file_on(fs, &root.join(&path))?);
    }
    Ok(hashes)
}

/// Every path an edit reads or writes, deduplicated and ordered.
pub fn touched_paths(edit: &WorkspaceEdit) -> Vec<String> {
    let mut paths: Vec<String> = edit
        .changes
        .iter()
        .flat_map(|change| match change {
            FileEdit::Change { path, .. } | FileEdit::Create { path } => vec![path.clone()],
            FileEdit::Rename { from, to } => vec![from.clone(), to.clone()],
        })
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

/// Replace the given ranges in one file.
fn apply_text_edits(fs: &dyn tddy_fs_contract::Fs, path: &Path, edits: &[TextEdit]) -> Result<()> {
    if edits.is_empty() {
        return Ok(());
    }

    let contents = fs.read_to_string(path)?;
    fs.write(path, edited(contents, edits)?.as_bytes())?;
    Ok(())
}

/// `contents` with every range replaced.
///
/// Ranges arriving in a single edit share one coordinate space, so they are applied last-first; that
/// way an earlier replacement cannot shift the offsets of one still to be applied.
///
/// This is the one place that folds edits into text. The dry run needs the same fold in memory, and
/// a second implementation of it would be free to disagree with the one that writes to disk.
pub fn edited(mut contents: String, edits: &[TextEdit]) -> Result<String> {
    let mut ordered: Vec<&TextEdit> = edits.iter().collect();
    ordered.sort_by_key(|edit| (edit.range.start.line, edit.range.start.col));

    for edit in ordered.into_iter().rev() {
        let span = byte_span(&contents, edit.range)?;
        contents.replace_range(span, &edit.new_text);
    }

    Ok(contents)
}

/// Resolve a one-based line/column range to a byte range in `contents`.
fn byte_span(contents: &str, range: Range) -> Result<std::ops::Range<usize>> {
    let start = byte_offset(contents, range.start.line, range.start.col)?;
    let end = byte_offset(contents, range.end.line, range.end.col)?;
    Ok(start..end.max(start))
}

/// Resolve a one-based line/column to a byte offset in `contents`.
///
/// `pub(crate)` because `crate_move` authors edits of its own and has to address them in the same
/// coordinates this module reads them back in — a second implementation would be free to disagree
/// with the one that writes to disk, which is the reason [`edited`] is shared for the same job.
pub(crate) fn byte_offset(contents: &str, line: u32, col: u32) -> Result<usize> {
    let mut offset = 0usize;
    for _ in 1..line {
        match contents[offset..].find('\n') {
            // Past the last line: address the end of the file, which is how an append is expressed.
            None => return Ok(contents.len()),
            Some(index) => offset += index + 1,
        }
    }
    let line_end = contents[offset..]
        .find('\n')
        .map_or(contents.len(), |i| offset + i + 1);
    let column_offset = contents[offset..line_end]
        .char_indices()
        .nth(col.saturating_sub(1) as usize)
        .map_or(line_end - offset, |(index, _)| index);
    Ok((offset + column_offset).min(contents.len()))
}

/// Remove every directory a vacated path left empty, walking up from the path's own directory
/// while each is empty, and stopping at the first that is not, or at `root`.
///
/// `git mv` moves files, and git tracks no directories, so a moved module's directory stays on disk
/// with nothing in it. A directory that still holds anything — a data file no `mod` reaches, a
/// `.DS_Store` — is left as it is, and so is `root` itself. Whatever writes into a removed directory
/// later creates it again (`git_move`, a rollback's restore).
pub(crate) fn remove_emptied_directories<'a>(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    vacated: impl IntoIterator<Item = &'a str>,
) -> Result<()> {
    for path in vacated {
        for directory in Path::new(path).ancestors().skip(1) {
            if directory.as_os_str().is_empty() {
                break;
            }
            match fs.read_dir(&root.join(directory)) {
                Ok(entries) => {
                    if !entries.is_empty() {
                        break;
                    }
                }
                // Already swept through another vacated path.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            }
            fs.remove_dir(&root.join(directory))?;
        }
    }
    Ok(())
}

/// Move a file with `git mv`, creating the destination directory first. Preserves history.
fn git_move(
    git: &tddy_git_exec_contract::GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    from: &str,
    to: &str,
    spawns: &SpawnRecorder,
) -> Result<()> {
    if let Some(parent) = Path::new(to).parent() {
        fs.create_dir_all(&root.join(parent))?;
    }
    run_git(git, root, &["mv", from, to], spawns)
}

/// Materialise a file the engine invented and register it with git, so its text edits are staged
/// as part of the restructure rather than left as an untracked stray.
fn create_tracked_file(
    git: &tddy_git_exec_contract::GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    path: &str,
    spawns: &SpawnRecorder,
) -> Result<()> {
    let absolute = root.join(path);
    if let Some(parent) = absolute.parent() {
        fs.create_dir_all(parent)?;
    }
    if !fs.exists(&absolute) {
        fs.write(&absolute, b"")?;
    }
    run_git(git, root, &["add", "-N", path], spawns)
}

/// What a git command printed, for the reads that need an answer rather than an effect.
///
/// Lives here because this module is the only one that touches the filesystem, and reading a blob out
/// of a ref is the same kind of access as moving a file into place.
pub fn git_output(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    args: &[&str],
    spawns: &SpawnRecorder,
) -> Result<String> {
    let mut command = spawns.command(git.path());
    command.args(args).current_dir(root);
    let output = spawns.output(purpose::GIT, &mut command)?;
    if !output.status.success() {
        return Err(RestructureError::MalformedPlan(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub(crate) fn run_git(
    git: &tddy_git_exec_contract::GitProgram,
    root: &Path,
    args: &[&str],
    spawns: &SpawnRecorder,
) -> Result<()> {
    let mut command = spawns.command(git.path());
    command.args(args).current_dir(root);
    let output = spawns.output(purpose::GIT, &mut command)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(RestructureError::MalformedPlan(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

/// SHA-256 of one file. A file that does not exist hashes as empty, so a creation's pre-state and
/// a deletion's post-state are both expressible.
pub fn hash_file_on(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> Result<String> {
    let contents = match fs.read(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    Ok(format!("sha256:{:x}", Sha256::digest(&contents)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{FileEdit, Position, Range, TextEdit, WorkspaceEdit};
    use crate::RestructureError;

    fn git_workspace() -> tempfile::TempDir {
        let workspace = tempfile::tempdir().unwrap();
        let root = workspace.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/shapes.ts"), "export const a = 1;\n").unwrap();
        for args in [
            vec!["init", "--quiet"],
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.com",
                "commit",
                "--quiet",
                "-m",
                "baseline",
            ],
        ] {
            tddy_workspace_bins::git_stub::command()
                .args(args)
                .current_dir(root)
                .status()
                .unwrap();
        }
        workspace
    }

    /// A committed git worktree holding exactly `files` (relative path, contents).
    fn a_git_workspace_holding(files: &[&str]) -> tempfile::TempDir {
        let workspace = tempfile::tempdir().unwrap();
        for file in files {
            let path = workspace.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "pub fn f() {}\n").unwrap();
        }
        for args in [
            vec!["init", "--quiet"],
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.com",
                "commit",
                "--quiet",
                "-m",
                "baseline",
            ],
        ] {
            tddy_workspace_bins::git_stub::command()
                .args(args)
                .current_dir(workspace.path())
                .status()
                .unwrap();
        }
        workspace
    }

    fn git(root: &Path, args: &[&str]) -> String {
        let output = tddy_workspace_bins::git_stub::command()
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    /// `#reshape` 9/19: what `git mv` would refuse is a file git has never seen — not one the
    /// engine `git add -N`'d earlier in the run, and not one the index already holds.
    #[test]
    fn counts_a_file_the_engine_created_in_the_same_run_as_tracked_and_names_one_git_has_never_seen(
    ) {
        // Given a committed file, a file added with intent-to-add, and one never added
        let workspace = git_workspace();
        let root = workspace.path();
        std::fs::write(root.join("src/created.ts"), "export const b = 1;\n").unwrap();
        git(root, &["add", "-N", "src/created.ts"]);
        std::fs::write(root.join("src/stray.ts"), "export const c = 1;\n").unwrap();
        let moving_all_three = WorkspaceEdit {
            changes: ["shapes", "created", "stray"]
                .into_iter()
                .map(|name| FileEdit::Rename {
                    from: format!("src/{name}.ts"),
                    to: format!("src/moved/{name}.ts"),
                })
                .collect(),
        };

        // When the edit's untracked rename sources are asked for
        let untracked = untracked_move_sources(
            &tddy_workspace_bins::git_stub::git_program(),
            root,
            &moving_all_three,
            &crate::Overlay::new(),
            &SpawnRecorder::discard(),
        )
        .unwrap();

        // Then only the file git has never seen is named
        assert_eq!(untracked, vec!["src/stray.ts".to_string()]);
    }

    /// The two other ways a source is the run's own, though git has never seen it: the same edit
    /// creates it, or an earlier operation of a run that has written nothing yet introduced it.
    #[test]
    fn counts_a_source_the_same_edit_creates_or_an_earlier_operation_introduced_as_tracked() {
        // Given a worktree where git has never seen `src/fresh.ts` or `src/earlier.ts`
        let workspace = git_workspace();
        let root = workspace.path();
        // And an unwritten run whose earlier operation created `src/earlier.ts`
        let mut overlay = crate::Overlay::new();
        overlay
            .record(
                &tddy_fs_testing::DiskFs,
                root,
                &WorkspaceEdit {
                    changes: vec![FileEdit::Create {
                        path: "src/earlier.ts".to_string(),
                    }],
                },
            )
            .unwrap();
        // And an edit that creates `src/fresh.ts` and moves it, and moves `src/earlier.ts`
        let creating_and_moving = WorkspaceEdit {
            changes: vec![
                FileEdit::Create {
                    path: "src/fresh.ts".to_string(),
                },
                FileEdit::Rename {
                    from: "src/fresh.ts".to_string(),
                    to: "src/moved/fresh.ts".to_string(),
                },
                FileEdit::Rename {
                    from: "src/earlier.ts".to_string(),
                    to: "src/moved/earlier.ts".to_string(),
                },
            ],
        };

        // When the edit's untracked rename sources are asked for
        let untracked = untracked_move_sources(
            &tddy_workspace_bins::git_stub::git_program(),
            root,
            &creating_and_moving,
            &overlay,
            &SpawnRecorder::discard(),
        )
        .unwrap();

        // Then neither is named
        assert_eq!(untracked, Vec::<String>::new());
    }

    #[test]
    fn accepts_a_directory_inside_a_git_worktree() {
        let workspace = git_workspace();

        assert!(ensure_git_worktree(
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &SpawnRecorder::discard(),
        )
        .is_ok());
    }

    /// `git mv` is how history survives a restructure, so a plain directory is a hard error rather
    /// than a quiet downgrade to `fs::rename`.
    #[test]
    fn refuses_a_directory_that_is_not_a_git_worktree() {
        let workspace = tempfile::tempdir().unwrap();

        let outcome = ensure_git_worktree(
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &SpawnRecorder::discard(),
        );

        assert!(matches!(
            outcome,
            Err(RestructureError::NotAGitWorktree { .. })
        ));
    }

    #[test]
    fn writes_text_edits_into_the_named_file() {
        let workspace = git_workspace();
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Change {
                path: "src/shapes.ts".to_string(),
                edits: vec![TextEdit {
                    range: Range {
                        start: Position { line: 1, col: 1 },
                        end: Position { line: 2, col: 1 },
                    },
                    new_text: "export const a = 2;\n".to_string(),
                }],
            }],
        };

        apply_workspace_edit_on(
            &tddy_fs_testing::DiskFs,
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &edit,
            &SpawnRecorder::discard(),
        )
        .unwrap();

        let contents = std::fs::read_to_string(workspace.path().join("src/shapes.ts")).unwrap();
        assert_eq!(contents, "export const a = 2;\n");
    }

    #[test]
    fn records_a_move_as_a_git_rename() {
        let workspace = git_workspace();
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Rename {
                from: "src/shapes.ts".to_string(),
                to: "src/geometry/shapes.ts".to_string(),
            }],
        };

        apply_workspace_edit_on(
            &tddy_fs_testing::DiskFs,
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &edit,
            &SpawnRecorder::discard(),
        )
        .unwrap();

        let status = git(workspace.path(), &["status", "--short", "--renames"]);
        assert!(status.starts_with('R'), "expected a rename, got: {status}");
    }

    #[test]
    fn keeps_history_reachable_from_a_moved_file() {
        let workspace = git_workspace();
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Rename {
                from: "src/shapes.ts".to_string(),
                to: "src/geometry/shapes.ts".to_string(),
            }],
        };

        apply_workspace_edit_on(
            &tddy_fs_testing::DiskFs,
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &edit,
            &SpawnRecorder::discard(),
        )
        .unwrap();
        // `--follow` reads committed history, and the executor deliberately does not commit for
        // the caller. Committing the staged rename here is what the caller would do next.
        tddy_workspace_bins::git_stub::command()
            .args([
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.com",
                "commit",
                "--quiet",
                "-m",
                "move",
            ])
            .current_dir(workspace.path())
            .status()
            .unwrap();

        let history = git(
            workspace.path(),
            &[
                "log",
                "--follow",
                "--oneline",
                "--",
                "src/geometry/shapes.ts",
            ],
        );
        assert!(history.contains("baseline"), "history was lost: {history}");
    }

    #[test]
    fn tracks_a_file_the_engine_created_so_its_edits_are_staged() {
        let workspace = git_workspace();
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Create {
                path: "src/geometry.ts".to_string(),
            }],
        };

        apply_workspace_edit_on(
            &tddy_fs_testing::DiskFs,
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &edit,
            &SpawnRecorder::discard(),
        )
        .unwrap();

        let status = git(workspace.path(), &["status", "--short", "src/geometry.ts"]);
        assert!(
            !status.starts_with("??"),
            "file was left untracked: {status}"
        );
    }

    #[test]
    fn a_rename_removes_the_directory_it_emptied_and_every_empty_ancestor_below_the_root() {
        // Given a module directory two levels deep, holding the only file under `src/host`
        let workspace = a_git_workspace_holding(&["src/lib.rs", "src/host/attachments/staging.rs"]);
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Rename {
                from: "src/host/attachments/staging.rs".to_string(),
                to: "src/split/attachments/staging.rs".to_string(),
            }],
        };

        // When the file moves away
        apply_workspace_edit_on(
            &tddy_fs_testing::DiskFs,
            &tddy_workspace_bins::git_stub::git_program(),
            workspace.path(),
            &edit,
            &SpawnRecorder::discard(),
        )
        .unwrap();

        // Then the directories it emptied are gone, and the one that still holds a file stays
        assert!(
            !workspace.path().join("src/host").exists(),
            "the directories the move emptied are still on disk"
        );
        assert!(workspace.path().join("src/lib.rs").exists());
    }

    #[test]
    fn a_rename_keeps_a_directory_that_still_holds_a_file() {
        // Given a module directory that also holds a data file no move touches
        let workspace = a_git_workspace_holding(&[
            "src/host/attachments/staging.rs",
            "src/host/attachments/fixture.txt",
        ]);
        std::fs::remove_file(workspace.path().join("src/host/attachments/staging.rs")).unwrap();

        // When the directories the vacated file left are swept
        remove_emptied_directories(
            &tddy_fs_testing::DiskFs,
            workspace.path(),
            ["src/host/attachments/staging.rs"],
        )
        .unwrap();

        // Then the directory holding the data file is kept
        assert!(workspace
            .path()
            .join("src/host/attachments/fixture.txt")
            .exists());
    }

    #[test]
    fn an_empty_directory_no_rename_vacated_is_left_alone() {
        // Given an empty directory beside the one a file left
        let workspace = a_git_workspace_holding(&["src/lib.rs", "src/host/attachments.rs"]);
        std::fs::create_dir_all(workspace.path().join("src/scratch")).unwrap();
        std::fs::remove_file(workspace.path().join("src/host/attachments.rs")).unwrap();

        // When the directories the vacated file left are swept
        remove_emptied_directories(
            &tddy_fs_testing::DiskFs,
            workspace.path(),
            ["src/host/attachments.rs"],
        )
        .unwrap();

        // Then the vacated directory is gone and the unrelated empty one is not
        assert!(!workspace.path().join("src/host").exists());
        assert!(workspace.path().join("src/scratch").is_dir());
    }

    #[test]
    fn hashes_every_file_an_edit_touches() {
        let workspace = git_workspace();
        let edit = WorkspaceEdit {
            changes: vec![FileEdit::Change {
                path: "src/shapes.ts".to_string(),
                edits: vec![],
            }],
        };

        let hashes =
            hash_touched_files_on(&tddy_fs_testing::DiskFs, workspace.path(), &edit).unwrap();

        assert_eq!(hashes.len(), 1);
        assert!(hashes["src/shapes.ts"].starts_with("sha256:"));
    }
}
