//! Which modules name a moved item from outside the lines that move.

use std::collections::BTreeMap;
use std::ops::Range;

use super::assemble::Moving;
use super::sites::module_of_file;
use super::text::enclosing_modules;

/// The modules that name the item from outside the lines that move, or `None` when a file outside
/// the crate does, which only a `pub` item can have.
pub(super) fn users_of(
    moving: &Moving<'_>,
    texts: &BTreeMap<String, String>,
    region: &Range<usize>,
    name: &str,
) -> Option<Vec<Vec<String>>> {
    let mut users = Vec::new();
    for site in moving.sites.iter().filter(|site| site.name == name) {
        if site.path == moving.source_file && region.contains(&site.offset) {
            continue;
        }
        let base = module_of_file(
            moving.workspace.fs,
            moving.workspace.root,
            &moving.package.crate_name,
            &site.path,
        )?;
        let inside = enclosing_modules(&texts[&site.path], site.offset);
        users.push(base.into_iter().chain(inside).collect());
    }
    Some(users)
}
