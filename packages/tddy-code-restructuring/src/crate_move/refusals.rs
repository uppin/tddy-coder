use std::path::Path;

use crate::crate_move::moving;
use crate::registry::Workspace;

use super::contract_crates::interface_at;
use super::dependents::Dependents;
use super::interface_destination;

use super::malformed;

use super::Result;

/// A move that would make the two crates depend on each other is refused rather than written.
///
/// The crate the module left goes on naming it either way — through a facade, or through the
/// callers this operation re-points — so it gains a dependency on the destination. If the moved
/// code still names the crate it left, the destination depends on it back, and cargo refuses that
/// pair with an error naming neither the module nor the operation that produced it. Refusing here
/// names both, and names every path that forced it.
pub(crate) fn refuse_a_dependency_cycle(
    moving: &moving::Move,
    origin_paths: &[String],
    keeps_naming_it: &Dependents,
) -> Result<()> {
    interface_destination::refuse_an_edge_to_the_implementation(moving, origin_paths)?;
    if !keeps_naming_it.contains(&moving.origin.dir) || origin_paths.is_empty() {
        return Ok(());
    }

    Err(malformed(format!(
        "`{}` still names `{}` ({}), so the destination would depend on the crate it left while \
         that crate goes on naming the module it lost — move what those paths reach, or move the \
         module's own dependencies with it",
        moving.source,
        moving.origin.package,
        origin_paths.join(", ")
    )))
}

/// The crate directory a file belongs to — the nearest ancestor with a `Cargo.toml`, or whose build file
/// declares an interface.
pub(crate) fn crate_holding(workspace: &Workspace<'_>, file: &str) -> Result<String> {
    let mut above = Path::new(file).parent();
    while let Some(candidate) = above {
        if workspace.root.join(candidate).join("Cargo.toml").exists() {
            return Ok(candidate.display().to_string());
        }
        let directory = candidate.display().to_string();
        if interface_at(workspace, &format!("//{directory}"))?.is_some() {
            return Ok(directory);
        }
        above = candidate.parent();
    }

    Err(malformed(format!(
        "`{file}` is in no crate — no `Cargo.toml` stands above it, so there is no manifest to \
         give the dependency its re-pointed path needs"
    )))
}
