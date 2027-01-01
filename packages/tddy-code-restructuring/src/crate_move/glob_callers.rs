//! The globs of a moving module that its callers write: `use origin::module::*;`.
//!
//! A language server reports a caller of this kind at each name its code uses, where no path is
//! written, and reports nothing at the `*`. So the globs are read from the text of every file that
//! holds a reference to the module. Once the module has left with no facade its old path is gone, so
//! each of them is re-pointed, whichever name made the file a caller.

use std::collections::BTreeSet;
use std::ops::Range;

use super::source_scan::{masked_code, sightings};
use super::survey::resolved_against;
use super::{
    header, malformed, manifest_edits, reexports, use_group, CallerRewrite, ItemReferences, Move,
    PlannedRewrite, Result,
};
use crate::item_anchor::module_path_of_on;
use crate::registry::Workspace;

/// The re-pointing of every glob of the module in `file`, in each file outside `travelling` that
/// `declarations` are referenced from.
///
/// # Errors
///
/// Refuses a glob that is a member of the module's own group (`use origin::module::{self, *};`): the
/// group rewrite takes a module's glob as one path.
pub(super) fn repointed(
    workspace: &Workspace<'_>,
    moving: &Move,
    file: &str,
    declarations: &[ItemReferences],
    travelling: &BTreeSet<String>,
) -> Result<Vec<(CallerRewrite, PlannedRewrite)>> {
    let module = module_path_of_on(workspace.fs, workspace.root, file)?.join("::");
    let callers: BTreeSet<&String> = declarations
        .iter()
        .flat_map(|item| &item.referenced_at)
        .map(|reference| &reference.path)
        .filter(|path| !travelling.contains(*path))
        .collect();

    let mut found = Vec::new();
    for caller in callers {
        let text = workspace.read(caller)?;
        for glob in globs_of(&text) {
            if !names(workspace, moving, caller, &glob, &module)? {
                continue;
            }
            let Some(span) = glob.path else {
                let line = manifest_edits::position_of(&text, glob.at).line;
                return Err(malformed(format!(
                    "{caller}:{line} imports everything in `{}` as a member of a group of that \
                     module, which the move cannot re-point: write `use {}::*;` as a statement of \
                     its own first",
                    moving.module, glob.written
                )));
            };
            let Some(to) = header::repointed(&glob.written, caller, moving) else {
                continue;
            };
            found.push((
                CallerRewrite {
                    path: caller.clone(),
                    from: format!("{}::*", glob.written),
                    to: format!("{to}::*"),
                },
                PlannedRewrite {
                    path: caller.clone(),
                    span,
                    to,
                },
            ));
        }
    }
    Ok(found)
}

/// One `*` of a `use` statement.
struct Glob {
    at: usize,
    /// The whole path before it, with what the groups around it write: `origin::module`.
    written: String,
    /// The bytes of the path directly before its `::`, `None` when it stands in a group by itself.
    path: Option<Range<usize>>,
    /// The inline modules its statement sits in, outermost first.
    modules: Vec<String>,
}

/// Every glob the `use` statements of `text` write.
fn globs_of(text: &str) -> Vec<Glob> {
    let code = masked_code(text);
    let scopes = sightings(text);
    let mut found = Vec::new();
    for statement in use_group::use_statements(&code) {
        let Some(scope) = scopes
            .iter()
            .find(|sighting| sighting.in_use && statement.contains(&sighting.head_at))
        else {
            continue;
        };
        for (offset, _) in code[statement.clone()].match_indices('*') {
            let at = statement.start + offset;
            let path = code[..at].strip_suffix("::").map(|head| {
                let before = head.trim_end_matches(|character| {
                    character == ':' || header::is_path_character(character)
                });
                let leading = head[before.len()..]
                    .find(|character| character != ':')
                    .unwrap_or(0);
                before.len() + leading..head.len()
            });
            let (from, written) = match &path {
                Some(span) => (span.start, &text[span.clone()]),
                None => (at, ""),
            };
            let written =
                use_group::leaf_path(&text[statement.clone()], from - statement.start, written);
            found.push(Glob {
                at,
                written,
                path,
                modules: scope.modules.clone(),
            });
        }
    }
    found
}

/// Whether `glob`, written in `caller`, names the module at `module`, a path from the extern name of
/// the crate it leaves, directly or through a re-export of that crate.
fn names(
    workspace: &Workspace<'_>,
    moving: &Move,
    caller: &str,
    glob: &Glob,
    module: &str,
) -> Result<bool> {
    let relative = matches!(
        glob.written.split("::").next(),
        Some("crate" | "self" | "super")
    );
    let resolved = if relative {
        // A test, example or bench is a crate of its own: its `crate::` is never the origin's.
        let Ok(path) = module_path_of_on(workspace.fs, workspace.root, caller) else {
            return Ok(false);
        };
        let Some((crate_name, above)) = path.split_first() else {
            return Ok(false);
        };
        let within: Vec<String> = above.iter().chain(&glob.modules).cloned().collect();
        resolved_against(&glob.written, crate_name, &within)?
    } else {
        glob.written.clone()
    };
    if resolved == module {
        return Ok(true);
    }
    let in_the_origin = resolved
        .strip_prefix(moving.origin.extern_name.as_str())
        .is_some_and(|rest| rest.starts_with("::"));
    Ok(in_the_origin && reexports::followed(workspace, &moving.origin, &resolved)? == module)
}
