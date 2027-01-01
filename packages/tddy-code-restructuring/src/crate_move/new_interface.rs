//! An interface a crate move creates: the `api/` of the crate above it, which has none yet.
//!
//! An interface is more than its directory. The crate it belongs to says in its build file that it has
//! one and re-exports it from its root, and the flat-dependency guard reads only the packages the root
//! build file lists. A move that creates an interface writes all of it, in the shape the workspace's
//! other interfaces have.

use super::bazel_deps::{build_file_at, read};
use super::build_file;
use super::destination::declared_package_name;
use super::manifest_edits::module_declaration;
use super::new_crate::{NewCrate, Seeded, Skeleton};
use super::{malformed, Result};
use crate::registry::Workspace;
use crate::rust_build::{BUILD_FILES, MODULE_FILE};

/// The rule of a crate that can have an interface.
const CRATE_RULE: &str = "tddy_rust_crate";
/// The list of the root build file that the flat-dependency guard reads packages from.
const GUARDED_PACKAGES: &str = "FLAT_DEPENDENCY_PACKAGES";

/// Whether `creation` is of an interface: an `api/` in a workspace Bazel builds.
pub(super) fn is_created_by(workspace: &Workspace<'_>, creation: &NewCrate) -> Result<bool> {
    Ok(creation.dir.ends_with("/api") && read(workspace, MODULE_FILE)?.is_some())
}

/// The crate an interface at `dir` belongs to.
fn crate_of(dir: &str) -> &str {
    dir.strip_suffix("/api").unwrap_or(dir)
}

/// Why the interface `creation` names cannot be created, if it cannot.
pub(super) fn refusal(workspace: &Workspace<'_>, creation: &NewCrate) -> Result<Option<String>> {
    let dir = &creation.dir;
    if build_file_at(workspace, dir)?.is_some() {
        return Ok(Some(format!(
            "`{dir}` is already an interface — drop `name` to move into it"
        )));
    }
    let above = crate_of(dir);
    let manifest = read(workspace, &format!("{above}/Cargo.toml"))?.unwrap_or_default();
    let Some(package) = declared_package_name(&manifest) else {
        return Ok(Some(format!(
            "`{dir}` is the interface of the crate at `{above}`, and there is none"
        )));
    };
    if creation.package != format!("{package}-api") {
        return Ok(Some(format!(
            "`{dir}` is the interface of `{package}`, so its `name` is `{package}-api`, not `{}`",
            creation.package
        )));
    }
    let Some((path, text)) = build_file_at(workspace, above)? else {
        return Ok(Some(format!(
            "`{above}` has no BUILD.bazel to say it has an interface"
        )));
    };
    let calls = build_file::calls(&text);
    let Some(rule) = calls.iter().find(|call| call.rule == CRATE_RULE) else {
        return Ok(Some(format!(
            "{path} calls no `{CRATE_RULE}`, the rule of a crate with an interface"
        )));
    };
    if build_file::has_attribute(&text, rule, "has_api") {
        return Ok(Some(format!(
            "{path} gives `has_api` already, and `{dir}` has no BUILD.bazel"
        )));
    }
    let root = format!("{above}/src/lib.rs");
    if binds_api(&workspace.read(&root)?) {
        return Ok(Some(format!(
            "{root} binds `api` already, the name `{package}` re-exports its interface under"
        )));
    }
    Ok(None)
}

/// Whether the crate root `text` declares a module `api` or imports something under that name.
fn binds_api(text: &str) -> bool {
    let imported = text
        .lines()
        .filter(|line| !line.starts_with(' '))
        .any(|line| {
            let code = line.split("//").next().unwrap_or_default().trim_end();
            code.contains("use ") && (code.ends_with("::api;") || code.ends_with(" as api;"))
        });
    imported || module_declaration(text, "api").is_some()
}

/// The files `creation` starts as, and those of the crate and the workspace that say it is there.
pub(super) fn skeleton(workspace: &Workspace<'_>, creation: &NewCrate) -> Result<Skeleton> {
    let dir = &creation.dir;
    let above = crate_of(dir);
    let extern_name = creation.package.replace('-', "_");
    let name = extern_name.strip_suffix("_api").unwrap_or(&extern_name);
    let package = creation
        .package
        .strip_suffix("-api")
        .unwrap_or(&creation.package);

    let (build_path, build) = build_file_at(workspace, above)?
        .ok_or_else(|| malformed(format!("`{above}` has no BUILD.bazel")))?;
    let rule = build_file::calls(&build)
        .iter()
        .position(|call| call.rule == CRATE_RULE)
        .ok_or_else(|| malformed(format!("{build_path} calls no `{CRATE_RULE}`")))?;
    let root_path = format!("{above}/src/lib.rs");
    let root = workspace.read(&root_path)?;

    let mut files = vec![
        Seeded::created(
            format!("{dir}/{}", BUILD_FILES[0]),
            format!(
                "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    crate_name = \
                 \"{name}\",\n)\n"
            ),
        ),
        Seeded::created(
            format!("{dir}/lib.rs"),
            format!(
                "//! The crate root of the `{extern_name}` crate, the interface of `{package}`: `mod.rs` \
                 beside it\n//! holds the interface, and the implementation re-exports the \
                 crate.\n\n#[path = \"mod.rs\"]\npub mod api;\n"
            ),
        ),
        Seeded::created(
            format!("{dir}/mod.rs"),
            format!("//! The interface of `{package}`.\n\n"),
        ),
        Seeded::changed(
            build_path,
            build_file::with_flag(&build, rule, "has_api"),
            build,
        ),
        Seeded::changed(
            root_path,
            with_the_re_export(&root, &format!("pub use {extern_name}::api;\n")),
            root,
        ),
    ];
    files.extend(the_guard_s_list(workspace, dir)?);
    Ok(Skeleton { files })
}

/// `root` with `line` before its first item, below its documentation and inner attributes.
fn with_the_re_export(root: &str, line: &str) -> String {
    let mut at = 0;
    let mut depth = 0i32;
    for written in root.split_inclusive('\n') {
        let code = written.trim();
        let is_header = code.starts_with("//!") || code.starts_with("#![") || code.is_empty();
        if depth == 0 && !is_header {
            break;
        }
        if depth > 0 || code.starts_with("#![") {
            depth += code.matches('[').count() as i32 - code.matches(']').count() as i32;
        }
        at += written.len();
    }
    let (header, items) = root.split_at(at);
    let separator = if items.is_empty() { "" } else { "\n" };
    format!("{header}{line}{separator}{items}")
}

/// The root build file with the interface at `dir` in the list the flat-dependency guard reads. None
/// in a workspace without that list.
fn the_guard_s_list(workspace: &Workspace<'_>, dir: &str) -> Result<Option<Seeded>> {
    let Some(below) = dir.strip_prefix("packages/") else {
        return Ok(None);
    };
    let Some((path, text)) = build_file_at(workspace, "")? else {
        return Ok(None);
    };
    let listed = listed_below(&text, below);
    Ok((listed != text).then(|| Seeded::changed(path, listed, text)))
}

/// `root` with `package` in its guard's list: after the other parts of its crate, or last.
fn listed_below(root: &str, package: &str) -> String {
    let found = root
        .find(&format!("\n{GUARDED_PACKAGES} ="))
        .map(|at| at + 1)
        .or_else(|| root.starts_with(GUARDED_PACKAGES).then_some(0));
    let Some(list) = found else {
        return root.to_string();
    };
    let Some(end) = root[list..].find("\n]").map(|at| list + at + 1) else {
        return root.to_string();
    };
    let siblings = format!("\"{}/", crate_of(package));
    let mut at = end;
    let mut offset = list;
    for line in root[list..end].split_inclusive('\n') {
        offset += line.len();
        if line.trim_start().starts_with(&siblings) {
            at = offset;
        }
    }
    format!("{}    \"{package}\",\n{}", &root[..at], &root[at..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flat_dependency_guard_s_list_gains_the_interface_beside_its_crate_s_parts() {
        // Given the list of the root build file
        let root = "FLAT_DEPENDENCY_PACKAGES = _ON_BAZEL + [\n    \"tddy-a/contract\",\n    \
                    \"tddy-b/records\",\n]\n\nother = [\n    \"tddy-a/x\",\n]\n";

        // Then an interface goes after its crate's other parts, or last when it has none
        assert_eq!(
            listed_below(root, "tddy-a/api"),
            root.replace(
                "\"tddy-a/contract\",\n",
                "\"tddy-a/contract\",\n    \"tddy-a/api\",\n"
            )
        );
        assert_eq!(
            listed_below(root, "tddy-c/api"),
            root.replace(
                "\"tddy-b/records\",\n",
                "\"tddy-b/records\",\n    \"tddy-c/api\",\n"
            )
        );
    }
}
