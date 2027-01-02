//! A grouped `use` of the crate a moved test binary leaves — `use tddy_daemon::{a, b::C};` — whose
//! members need not be defined by the same crate.

use crate::crate_move::test_binary::defining::{repointed_path, Defining};
use crate::crate_move::test_binary::{Occurrence, TestBinaryMove};
use crate::crate_move::use_group::{self, Leaf};
use crate::crate_move::{malformed, Result};
use crate::edit::TextEdit;
use crate::registry::Workspace;

/// What becomes of one grouped `use` of the origin.
pub(super) struct Group {
    /// Where the statement ends, as a byte offset into the whole file.
    pub(super) ends_at: usize,
    /// The edit that re-points it, or `None` when the origin defines all it imports.
    pub(super) edit: Option<TextEdit>,
    /// The crate that defines each path it imports.
    pub(super) reached: Vec<Defining>,
}

/// The grouped `use` that `occurrence` opens, with each path it imports re-pointed at the crate that
/// defines it.
///
/// The statement is rewritten by the rule every other move uses ([`use_group`]): a group one crate
/// defines whole keeps its shape, and otherwise what the origin defines stays and every other member
/// gets a `use` of its own.
///
/// # Errors
///
/// Refuses a group that is in no `use` statement or that the rule cannot read, one that must be split
/// under an attribute, and a glob of the origin itself.
pub(super) fn repointed_group(
    workspace: &Workspace<'_>,
    moving: &TestBinaryMove,
    text: &str,
    occurrence: &Occurrence<'_>,
) -> Result<Group> {
    let origin = &moving.origin;
    let span = use_group::statement_containing(text, occurrence.at)
        .filter(|span| {
            use_group::split_use(&text[span.clone()])
                .is_some_and(|(_, tree)| tree.starts_with(occurrence.path))
        })
        .ok_or_else(|| {
            malformed(format!(
                "`{}` reaches several modules of `{}` at once and does not open a `use` statement — \
                 write one path per module",
                occurrence.path, origin.package
            ))
        })?;

    let mut leaves = Vec::new();
    let mut reached = Vec::new();
    for imported in use_group::imported_paths(&text[span.clone()])? {
        let (defining, renamed) = repointed_path(workspace, origin, &imported)?;
        let written = imported.strip_suffix("::*").unwrap_or(&imported);
        let rewritten = match renamed {
            Some((length, to)) => format!("{to}{}", &written[length..]),
            None => written.to_string(),
        };
        leaves.push(Leaf {
            written: written.to_string(),
            rewritten,
        });
        reached.push(defining);
    }

    let changes = leaves.iter().any(|leaf| leaf.rewritten != leaf.written);
    let edit = changes
        .then(|| use_group::statement_edit(&moving.source, text, span.clone(), &leaves))
        .transpose()?;
    Ok(Group {
        ends_at: span.end,
        edit,
        reached,
    })
}
