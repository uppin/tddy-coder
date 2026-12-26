//! Re-pointing the places that name a moved item.
//!
//! Every place comes from the server's own reference set, so a name written in a `use`, in a path in
//! a body, or bare through an import is found by what it resolves to, not by what it looks like. What
//! this reads is only the *shape* around each reported position: whether it ends a `use` item, a
//! qualified path, or stands alone.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;

use super::super::early_return::masked_to_code;
use super::super::seam_refusal;
use super::destination::Module;
use super::text::{enclosing_modules, qualifier_start, scope_of, use_insertion, Edit};
use crate::crate_move::source_scan::items_of_module;
use crate::crate_move::use_group::members_of;
use crate::crate_move::use_group::split_use;
use crate::crate_move::use_group::use_statements;
use crate::item_anchor::module_path_of_on;
use crate::Result;

/// One place that names a moved item: the file, the byte offset of the name, and which item.
#[derive(Debug, Clone)]
pub(in crate::backends::rust) struct Site {
    pub(in crate::backends::rust) path: String,
    pub(in crate::backends::rust) offset: usize,
    pub(in crate::backends::rust) name: String,
}

/// The path of the destination as a file writes it: inside the crate, and from outside it.
pub(in crate::backends::rust) struct Qualifiers {
    pub(in crate::backends::rust) same_crate: String,
    pub(in crate::backends::rust) extern_crate: String,
}

/// What re-pointing a file needs to know about the move.
pub(in crate::backends::rust) struct Context<'a> {
    /// The port module paths are read through.
    pub(in crate::backends::rust) fs: &'a dyn tddy_fs_contract::Fs,
    pub(in crate::backends::rust) root: &'a Path,
    pub(in crate::backends::rust) destination: &'a Module,
    pub(in crate::backends::rust) crate_name: &'a str,
    pub(in crate::backends::rust) qualifiers: &'a Qualifiers,
    /// Whether callers are re-pointed. With a facade they are not: the old path still resolves.
    pub(in crate::backends::rust) repoint: bool,
    /// The lines that move, in the file that holds them.
    pub(in crate::backends::rust) region: (&'a str, Range<usize>),
    /// Files that move whole, with the module that owns them: a relative qualifier written in one
    /// is rebased with the file rather than re-pointed.
    pub(in crate::backends::rust) moved_files: &'a [String],
    /// The moved names that a facade in the file the lines left binds at its top level. A bare use
    /// of one there needs no import of its own: the facade already brings it into scope, and a
    /// second binding of the name is `E0252`.
    pub(in crate::backends::rust) bound_by_the_facade: &'a BTreeSet<String>,
    /// The run's account, for a qualifier this pass had to leave as today's full path (the
    /// destination's name is already taken in the site's scope).
    pub(in crate::backends::rust) notes: &'a RefCell<Vec<String>>,
}

impl Context<'_> {
    /// Whether the code at `offset` of `path` moves with the items.
    fn moves_with_the_code(&self, path: &str, offset: usize) -> bool {
        (self.region.0 == path && self.region.1.contains(&offset))
            || self.moved_files.iter().any(|file| file == path)
    }

    /// Whether the qualifier `written` in front of a moved name is left as written because the
    /// code it is in moves: a path that is only `self::`/`super::` steps still reaches the same
    /// module from the new place, and one with a named step is re-pointed instead.
    fn keeps_its_qualifier(&self, path: &str, offset: usize, written: &str) -> bool {
        let relative = written.starts_with("self::") || written.starts_with("super::");
        if self.moved_files.iter().any(|file| file == path) {
            return written
                .split("::")
                .all(|step| step.is_empty() || step == "self" || step == "super");
        }
        relative && self.moves_with_the_code(path, offset)
    }
}

/// The module a file is, below the crate root, when it is a file of the crate being moved within.
///
/// `None` for a file of another crate, or one outside `src/` (a test binary, an example), which name
/// the crate from outside.
pub(in crate::backends::rust) fn module_of_file(
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    crate_name: &str,
    path: &str,
) -> Option<Vec<String>> {
    let mut full = module_path_of_on(fs, root, path).ok()?;
    (full.first().map(String::as_str) == Some(crate_name)).then(|| full.split_off(1))
}

/// The edits that re-point `sites` in one file.
pub(in crate::backends::rust) fn edits_for_file(
    context: &Context<'_>,
    path: &str,
    text: &str,
    sites: &[&Site],
) -> Result<Vec<Edit>> {
    let masked = masked_to_code(text);
    let statements = use_statements(&masked);
    let base = module_of_file(context.fs, context.root, context.crate_name, path);
    let qualifier = if base.is_some() {
        &context.qualifiers.same_crate
    } else {
        &context.qualifiers.extern_crate
    };
    let in_region = |offset: usize| context.moves_with_the_code(path, offset);
    let in_destination = |offset: usize| {
        base.as_ref().is_some_and(|base| {
            let inside = enclosing_modules(text, offset);
            base.iter()
                .chain(&inside)
                .eq(context.destination.path.iter())
        })
    };

    let mut edits = Vec::new();
    let mut covered: BTreeSet<(Vec<String>, String)> = BTreeSet::new();
    let mut handled: BTreeSet<usize> = BTreeSet::new();

    for statement in &statements {
        let inside: Vec<&Site> = sites
            .iter()
            .copied()
            .filter(|site| statement.contains(&site.offset))
            .collect();
        if inside.is_empty() {
            continue;
        }
        handled.extend(inside.iter().map(|site| site.offset));
        let (heads, inside): (Vec<&Site>, Vec<&Site>) = inside
            .into_iter()
            .partition(|site| starts_a_path(&masked, site));
        if context.repoint {
            for site in heads {
                edits.extend(requalified(context, path, text, site, qualifier)?);
            }
        }
        if inside.is_empty() {
            continue;
        }
        let drop = in_destination(statement.start);
        for site in &inside {
            covered.insert((enclosing_modules(text, statement.start), site.name.clone()));
        }
        if context.repoint || drop {
            edits.push(rewrite_statement(
                path, text, statement, &inside, qualifier, drop,
            )?);
        }
    }

    if !context.repoint {
        return Ok(edits);
    }

    let mut needed: BTreeMap<Vec<String>, BTreeSet<&str>> = BTreeMap::new();
    for site in sites.iter().filter(|site| !handled.contains(&site.offset)) {
        if qualifier_start(text, site.offset) < site.offset {
            edits.extend(requalified(context, path, text, site, qualifier)?);
            continue;
        }
        if in_region(site.offset) || in_destination(site.offset) {
            continue;
        }
        let chain = enclosing_modules(text, site.offset);
        if chain.is_empty()
            && path == context.region.0
            && context.bound_by_the_facade.contains(&site.name)
        {
            continue;
        }
        let imported = covered
            .iter()
            .any(|(scope, name)| *name == site.name && chain.starts_with(scope));
        if !imported {
            needed.entry(chain).or_default().insert(&site.name);
        }
    }

    edits.extend(imports_for(text, qualifier, &needed));
    Ok(edits)
}

/// The `use` items that bring each name of `needed` into the module (reached through the inline
/// modules `chain`) that names it bare.
fn imports_for(
    text: &str,
    qualifier: &str,
    needed: &BTreeMap<Vec<String>, BTreeSet<&str>>,
) -> Vec<Edit> {
    needed
        .iter()
        .map(|(chain, names)| {
            let scope = scope_of(text, chain).unwrap_or(0..text.len());
            let (at, blank) = use_insertion(text, scope);
            let mut lines: String = names
                .iter()
                .map(|name| format!("use {qualifier}::{name};\n"))
                .collect();
            if blank {
                lines.push('\n');
            }
            Edit::insert(at, lines)
        })
        .collect()
}

/// Whether the name at `site` is followed by more of its path: it is a step on the way to
/// something else (`Kind::Variant`, `module::item`), not where the path ends.
fn starts_a_path(masked: &str, site: &Site) -> bool {
    masked[site.offset + site.name.len()..].starts_with("::")
}

/// The edits that point the qualifier written in front of `site` at the new home, or none when the
/// code moves and the qualifier still reaches the same place.
///
/// Only a qualifier can be re-pointed: a name that starts its path has nothing in front of it to
/// replace, and is refused rather than guessed at.
fn requalified(
    context: &Context<'_>,
    path: &str,
    text: &str,
    site: &Site,
    qualifier: &str,
) -> Result<Vec<Edit>> {
    let start = qualifier_start(text, site.offset);
    if start == site.offset {
        return Err(seam_refusal(format!(
            "`{}` in {path} starts a path inside a `use`, so it cannot be re-pointed: write the \
             path in full and plan again",
            site.name
        )));
    }
    let written = &text[start..site.offset];
    if context.keeps_its_qualifier(path, site.offset, written) {
        return Ok(Vec::new());
    }
    if let Some(kept) = short_form(context, path, text, site, written, qualifier) {
        return Ok(kept);
    }
    Ok(vec![Edit::replace(
        start..site.offset,
        format!("{qualifier}::"),
    )])
}

/// The edits that keep a one-segment module qualifier: the site reached the moved name as
/// `module::name` through a `use` in its scope, so it keeps that shape — the destination's last
/// segment is bound with a new `use`, and the qualifier rewritten to it. The old `use` is left for
/// the unused-import tidy to prune when nothing else needs it.
///
/// `None` when today's full path stands: the written qualifier is not a `use`-bound module, or the
/// destination's last segment is already taken in the scope by something else (which is named in
/// the notes, so the reader sees why the long path is there).
///
/// This is the item move's shape only: a `reparent_module` caller qualifies the module by its old
/// parent, which the full destination path re-points as it always did, so a module move (whose files
/// are carried whole) keeps its behaviour here.
fn short_form(
    context: &Context<'_>,
    path: &str,
    text: &str,
    site: &Site,
    written: &str,
    qualifier: &str,
) -> Option<Vec<Edit>> {
    if !context.moved_files.is_empty() {
        return None;
    }
    let module = written.strip_suffix("::")?;
    if module.is_empty() || module.contains("::") {
        return None;
    }
    let scope = scope_of(text, &enclosing_modules(text, site.offset))?;
    let items = items_of_module(&text[scope.clone()]);
    if !items
        .uses
        .iter()
        .any(|leaf| leaf.bound_name() == Some(module))
    {
        return None;
    }
    let last = qualifier.rsplit("::").next()?;
    let already = items
        .uses
        .iter()
        .any(|leaf| leaf.bound_name() == Some(last) && leaf.segments.join("::") == qualifier);
    let taken = items
        .uses
        .iter()
        .any(|leaf| leaf.bound_name() == Some(last))
        || items.children.iter().any(|child| child.name == last)
        || items.defined.iter().any(|defined| defined == last);
    if !already && taken {
        context.notes.borrow_mut().push(format!(
            "`{last}` is already in scope in {path}, so the call to `{}` keeps the full path \
             `{qualifier}`",
            site.name
        ));
        return None;
    }

    let start = qualifier_start(text, site.offset);
    let mut edits = vec![Edit::replace(start..site.offset, format!("{last}::"))];
    if !already {
        let (at, blank) = use_insertion(text, scope);
        let mut line = format!("use {qualifier};\n");
        if blank {
            line.push('\n');
        }
        edits.push(Edit::insert(at, line));
    }
    Some(edits)
}

/// The `use` item `statement`, written again with the names that moved pointing at their new home.
///
/// A plain `use a::b::name;` has its qualifier replaced. A name inside a group leaves the group and
/// gets a `use` of its own, which is the one thing a group cannot do — carry two qualifiers — and the
/// reason a nested group is refused rather than guessed at. `drop` is for the destination itself,
/// which has no use for an import of what it now defines.
fn rewrite_statement(
    path: &str,
    text: &str,
    statement: &Range<usize>,
    sites: &[&Site],
    qualifier: &str,
    drop: bool,
) -> Result<Edit> {
    let written = &text[statement.clone()];
    let refused = |why: &str| {
        seam_refusal(format!(
            "`{written}` in {path} {why}, so it cannot be re-pointed: write one `use` per path \
             and plan again"
        ))
    };
    let (head, tree) =
        split_use(written).ok_or_else(|| refused("has no `use` keyword this can read"))?;

    let Some(open) = tree.find('{') else {
        let (path_text, alias) = tree
            .split_once(" as ")
            .map_or((tree, String::new()), |(path_text, alias)| {
                (path_text.trim(), format!(" as {}", alias.trim()))
            });
        let name = path_text.rsplit("::").next().unwrap_or(path_text);
        if sites.len() != 1 || sites[0].name != name {
            return Err(refused(
                "names the moved item in a form this move does not read",
            ));
        }
        let replacement = if drop {
            destination_import(head, name, &alias)
        } else {
            format!("{head}use {qualifier}::{name}{alias};")
        };
        return Ok(Edit::replace(statement.clone(), replacement));
    };

    let prefix = tree[..open].trim_end();
    if !prefix.ends_with("::") || !tree.ends_with('}') {
        return Err(refused("is a group this move does not read"));
    }
    let members = members_of(&tree[open + 1..tree.len() - 1]);
    let (moved, kept): (Vec<&str>, Vec<&str>) = members.iter().copied().partition(|member| {
        let name = member.split_whitespace().next().unwrap_or_default();
        !member.contains("::")
            && !member.contains('{')
            && sites.iter().any(|site| site.name == name)
    });
    if moved.len() != sites.len() {
        return Err(refused("names a moved item inside a nested group"));
    }

    let mut lines = Vec::new();
    if !kept.is_empty() {
        lines.push(format!("{head}use {prefix}{{{}}};", kept.join(", ")));
    }
    lines.extend(moved_uses(head, qualifier, &moved, drop));
    Ok(Edit::replace(statement.clone(), lines.join("\n")))
}

/// The `use` of each group member that moved: one pointing at the new home, or for the destination
/// itself (`drop`) what [`destination_import`] keeps of it.
fn moved_uses(head: &str, qualifier: &str, moved: &[&str], drop: bool) -> Vec<String> {
    moved
        .iter()
        .map(|member| {
            if !drop {
                return format!("{head}use {qualifier}::{member};");
            }
            let (name, alias) = member
                .split_once(" as ")
                .map_or((*member, String::new()), |(name, alias)| {
                    (name.trim(), format!(" as {}", alias.trim()))
                });
            destination_import(head, name, &alias)
        })
        .filter(|line| !line.is_empty())
        .collect()
}

/// What the destination keeps of its own `use` of a name that moves into it: nothing for an
/// un-renamed import (it now defines the name), `{head}use self::{name}{alias};` for an aliased one,
/// whose alias the module still names (D1). `alias` is the written ` as other`, or empty.
fn destination_import(head: &str, name: &str, alias: &str) -> String {
    if alias.is_empty() {
        return String::new();
    }
    format!("{head}use self::{name}{alias};")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(text: &str, name: &str) -> Site {
        Site {
            path: "src/handler.rs".to_string(),
            offset: text.rfind(name).unwrap(),
            name: name.to_string(),
        }
    }

    fn rewritten(text: &str, name: &str, drop: bool) -> String {
        let statement = 0..text.find(';').unwrap() + 1;
        let site = site(text, name);
        let edit = rewrite_statement(
            "src/handler.rs",
            text,
            &statement,
            &[&site],
            "crate::answers",
            drop,
        )
        .unwrap();
        super::super::text::applied(text, &[edit]).unwrap()
    }

    #[test]
    fn re_points_the_qualifier_of_a_plain_use() {
        assert_eq!(
            rewritten("use crate::pairing::name;", "name", false),
            "use crate::answers::name;"
        );
    }

    #[test]
    fn keeps_an_alias_and_a_visibility_of_a_plain_use() {
        assert_eq!(
            rewritten(
                "pub(crate) use super::pairing::name as other;",
                "name",
                false
            ),
            "pub(crate) use crate::answers::name as other;"
        );
    }

    #[test]
    fn the_destination_keeps_an_aliased_import_of_the_moved_item_as_a_self_import() {
        // Given the destination's own imports of the moving `name`: plain, aliased, and an aliased
        // member of a group
        let plain = "use crate::pairing::name;";
        let aliased = "pub(crate) use crate::pairing::name as other;";
        let grouped = "use crate::pairing::{name as other, kept};";

        // When each is rewritten for the module the item arrives in
        let (plain, aliased, grouped) = (
            rewritten(plain, "name", true),
            rewritten(aliased, "name", true),
            rewritten(grouped, "name", true),
        );

        // Then the plain import goes, and each alias stays bound to the item, now the module's own
        assert_eq!(plain, "");
        assert_eq!(aliased, "pub(crate) use self::name as other;");
        assert_eq!(
            grouped,
            "use crate::pairing::{kept};\nuse self::name as other;"
        );
    }

    #[test]
    fn takes_a_moved_name_out_of_a_group_into_a_use_of_its_own() {
        assert_eq!(
            rewritten("use crate::pairing::{name, other};", "name", false),
            "use crate::pairing::{other};\nuse crate::answers::name;"
        );
    }

    #[test]
    fn drops_the_import_of_a_name_the_destination_now_defines() {
        assert_eq!(rewritten("use crate::pairing::name;", "name", true), "");
    }

    #[test]
    fn refuses_a_name_inside_a_nested_group() {
        let text = "use crate::{pairing::{name}, other};";
        let statement = 0..text.len();
        let site = site(text, "name");

        let refusal = rewrite_statement(
            "src/a.rs",
            text,
            &statement,
            &[&site],
            "crate::answers",
            false,
        );

        assert!(refusal.is_err());
    }
}
