//! Which crate defines what a moved test binary reaches through the crate it leaves.

use std::collections::BTreeSet;

use crate::crate_move::destination::Destination;
use crate::crate_move::reexports::passed_on;
use crate::crate_move::{malformed, module_home, Result};
use crate::registry::Workspace;

/// The crate that defines what an origin-named path reaches, and its directory when it is one of
/// this workspace's own.
pub(super) struct Defining {
    pub(super) extern_name: String,
    pub(super) home: Option<Destination>,
}

/// The crate that defines what an origin-named path reaches, once the facades are walked through.
///
/// Two shapes are answered without walking anything. A bare `use <crate>;` names no module to
/// resolve, so the crate the test wrote is the one it means — there is no facade in a path with
/// nothing behind the crate name. A glob names everything the origin passes on and is refused.
///
/// # Errors
///
/// Refuses `<origin>::*`. Which crate defines it has as many answers as there are names behind it, and
/// unlike a group, which [`super::grouped_use`] reads, it does not say which of them the test uses.
fn defining_home(
    workspace: &Workspace<'_>,
    origin: &Destination,
    path: &str,
    rest: &str,
) -> Result<Defining> {
    if rest.is_empty() {
        return Ok(Defining {
            extern_name: origin.extern_name.clone(),
            home: Some(origin.clone()),
        });
    }
    if rest == "*" {
        return Err(malformed(format!(
            "`{path}` is everything `{}` passes on, which need not be defined by one crate — name the \
             paths the test uses, so each can be re-pointed at the crate that defines it",
            origin.package
        )));
    }

    crate_past_the_facades(workspace, origin, rest)
}

/// Walk the facades `<origin>::<rest>` is reached through, to the crate that defines it.
///
/// [`module_home::defining_crate`] resolves **one** re-export, which is all a module move needs:
/// the crate that hop names is one the origin's own manifest declares, so the dependency line can
/// be carried across verbatim. A test binary was written against whatever path compiled at the
/// time, and in this workspace that is up to two facades deep — `tddy_daemon::host_registry` is
/// `tddy-session-lifecycle`'s re-export of `tddy-host-service`'s module. Stopping at the first hop
/// re-points the test at a crate that merely passes the module on, which compiles and is still the
/// wrong crate; so the same resolution is applied again from each crate it lands in. That is why
/// this walks the parent operation's answer rather than restating it.
///
/// The walk stops at a crate that defines the module itself, at one this workspace does not reach
/// by a path dependency — a published crate's re-export is not ours to follow — and at one it has
/// already visited, which a pair of crates re-exporting each other would otherwise loop through.
///
/// # Errors
///
/// Refuses when a hop's crate cannot be read — a manifest the walk reaches has to be a crate's.
fn crate_past_the_facades(
    workspace: &Workspace<'_>,
    origin: &Destination,
    rest: &str,
) -> Result<Defining> {
    let mut visited = BTreeSet::from([origin.extern_name.clone()]);
    let mut current = origin.clone();

    loop {
        let reached = format!("{}::{rest}", current.extern_name);
        let Some(next) = module_home::defining_crate(workspace, &current, &reached)? else {
            break;
        };
        if next == current.extern_name || !visited.insert(next.clone()) {
            break;
        }
        let Some(further) = current.path_dependency(workspace, &next)? else {
            return Ok(Defining {
                extern_name: next,
                home: None,
            });
        };
        current = further;
    }

    Ok(Defining {
        extern_name: current.extern_name.clone(),
        home: Some(current),
    })
}

/// The crate that defines what `path` reaches, and what the head of `path` becomes when that is not the
/// origin: how many of its bytes are replaced, and by what.
pub(super) fn repointed_path(
    workspace: &Workspace<'_>,
    origin: &Destination,
    path: &str,
) -> Result<(Defining, Option<(usize, String)>)> {
    let (qualifier, rest) = path.split_once("::").unwrap_or((path, ""));
    let defining = defining_home(workspace, origin, path, rest)?;
    if defining.extern_name == origin.extern_name {
        return Ok((defining, None));
    }

    let renamed = match &defining.home {
        Some(_) => (qualifier.len(), defining.extern_name.clone()),
        None => passed_on(workspace, origin, path, &defining.extern_name)?,
    };
    Ok((defining, Some(renamed)))
}
