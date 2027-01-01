use super::crate_holding;

use crate::{
    crate_move::{destination, header, manifest_edits},
    registry::Workspace,
};

use super::malformed;

use std::path::Path;

use super::Result;

/// The module file's own name — the identifier `mod` declares.
pub(crate) fn module_name(source: &str) -> Result<String> {
    let stem = Path::new(source)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or_else(|| malformed(format!("`{source}` is not a Rust module file")))?;

    // TODO(restructure-engine): moving a binary or crate root (`main.rs`, `lib.rs`) is not a
    // supported move. See
    // docs/dev/todo/2026-10-21-restructure-cannot-move-a-binary-root-or-a-test-crate.md and
    // docs/dev/todo/2026-10-21-restructure-cannot-reparent-modules-declared-in-a-binary-root.md
    if matches!(stem, "lib" | "main" | "mod") {
        return Err(malformed(format!(
            "`{source}` is a crate or module root, not a module — moving one moves everything it \
             declares, which is a plan of its own"
        )));
    }
    Ok(stem.to_string())
}

/// Where a module sits in its crate: the crate that owns it, and the file that declares it.
///
/// Replaces the crate-root-only assumption [`source_crate_of`] encodes. A top-level module is
/// declared by `<crate>/src/lib.rs`; a nested one by its parent's own module file, which Rust 2018
/// allows to be either `<crate>/src/<parent>.rs` or `<crate>/src/<parent>/mod.rs`. Both are looked
/// for, and the refusal survives only for a parent that exists as neither.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleHome {
    /// The crate directory, relative to the repository root — `packages/tddy-daemon`.
    pub crate_dir: String,
    /// The file carrying this module's `mod` declaration. The crate root for a top-level module,
    /// the parent's own module file otherwise.
    pub declared_in: String,
    /// The module path inside the crate, outermost first — `["model_registry", "store"]` for a
    /// nested module, `["host_registry"]` for a top-level one.
    pub path: Vec<String>,
}

impl ModuleHome {
    /// Whether the crate root declares this module itself.
    #[must_use]
    pub fn is_top_level(&self) -> bool {
        self.path.len() == 1
    }
}

/// The module path of the library file `file`, from the extern name of its crate: `["x", "a", "b"]`, or
/// `["x_api", "api", "a"]` in an interface.
///
/// # Errors
///
/// Refuses a file outside its crate's library, and one in no crate.
pub(crate) fn module_path_in(workspace: &Workspace<'_>, file: &str) -> Result<Vec<String>> {
    let krate = crate_holding(workspace, file).and_then(|dir| {
        let kind = destination::DestinationKind::at(workspace, &dir)?;
        Ok((kind == destination::DestinationKind::Interface).then_some(dir))
    });
    let Some(dir) = krate? else {
        return crate::item_anchor::module_path_of_on(workspace.fs, workspace.root, file);
    };
    let interface = destination::Destination::read_in(workspace, &dir)?;
    let below = file
        .strip_prefix(&format!("{dir}/"))
        .and_then(|below| below.strip_suffix(".rs"))
        .unwrap_or_default();
    let mut path = vec![interface.extern_name];
    if below == "lib" {
        return Ok(path);
    }
    path.extend(interface.kind.modules_path());
    path.extend(below.split('/').map(str::to_string));
    if path.last().is_some_and(|last| last == "mod") {
        path.pop();
    }
    Ok(path)
}

/// Resolve a module file to the crate that owns it and the file that declares it.
///
/// This is what lets a **directory-shaped** subsystem move. `source_crate_of` requires
/// `<crate>/src/<module>.rs` and refuses everything deeper before rust-analyzer is spawned, which
/// is not an edge case — it is the normal shape of a subsystem worth extracting.
///
/// The nesting is not guessed: the anchor already carries it, and the parent's declaring file is
/// **located** on disk rather than assumed.
///
/// # Errors
///
/// Refuses when `source` is not under a crate's `src/`, and when the parent module exists as
/// neither `<crate>/src/<parent>.rs` nor `<crate>/src/<parent>/mod.rs` — naming both paths it
/// looked for.
pub fn module_home(workspace: &Workspace<'_>, source: &str, module: &str) -> Result<ModuleHome> {
    let crate_dir = crate_holding(workspace, source)?;
    let kind = destination::DestinationKind::at(workspace, &crate_dir)?;
    let modules_dir = kind.modules_dir(&crate_dir);
    let src_prefix = format!("{modules_dir}/");
    let within_src = source.strip_prefix(&src_prefix).ok_or_else(|| {
        malformed(format!(
            "`{source}` is not under `{src_prefix}` — `move_module_to_crate` moves a module \
             inside a crate's `src/` tree"
        ))
    })?;

    let below = module_path_within_src(within_src, module)?;
    let declared_in = match below.split_last() {
        Some((_, parent)) if !parent.is_empty() => {
            parent_declaring_file(workspace, &modules_dir, parent)?
        }
        _ => kind.declares_modules_in(&crate_dir),
    };
    let path = [kind.modules_path(), below].concat();

    Ok(ModuleHome {
        crate_dir,
        declared_in,
        path,
    })
}

/// The module path a file under `src/` carries, ending in `module`.
fn module_path_within_src(within_src: &str, module: &str) -> Result<Vec<String>> {
    let top_level = format!("{module}.rs");
    if within_src == top_level {
        return Ok(vec![module.to_string()]);
    }

    let nested_suffix = format!("/{module}.rs");
    if let Some(parent) = within_src.strip_suffix(&nested_suffix) {
        if parent.is_empty() {
            return Err(malformed(format!(
                "`{within_src}` is not a nested module file path this operation understands"
            )));
        }
        let path = parent
            .split('/')
            .map(str::to_string)
            .chain(std::iter::once(module.to_string()))
            .collect();
        return Ok(path);
    }

    Err(malformed(format!(
        "`{within_src}` is not `<crate>/src/{module}.rs` or \
         `<crate>/src/<parent>/…/{module}.rs`"
    )))
}

/// The parent's own module file — `<parent>.rs` or `<parent>/mod.rs`.
fn parent_declaring_file(
    workspace: &Workspace<'_>,
    modules_dir: &str,
    parent: &[String],
) -> Result<String> {
    let parent_base = parent.join("/");
    let as_rs = format!("{modules_dir}/{parent_base}.rs");
    let as_mod = format!("{modules_dir}/{parent_base}/mod.rs");

    if workspace.root.join(&as_rs).exists() {
        return Ok(as_rs);
    }
    if workspace.root.join(&as_mod).exists() {
        return Ok(as_mod);
    }

    Err(malformed(format!(
        "no parent module file for `{parent_base}` — looked for `{as_rs}` and `{as_mod}`"
    )))
}

/// The crate that **defines** what an origin-named path reaches, resolving one level of re-export.
///
/// A back-compat facade in the origin — `pub use tddy_daemon_kernel::config;` — makes
/// rust-analyzer canonicalise a caller's `crate::config::DaemonConfig` as
/// `tddy_daemon::config::DaemonConfig`. [`refuse_a_dependency_cycle`] reads that as the destination
/// depending on the crate it left, and refuses a move that is in fact clean.
///
/// Returns the defining crate's **extern name** when `path` resolves through a re-export, and
/// `None` when the origin genuinely defines the item — which is the case the refusal is for.
///
/// # Errors
///
/// Refuses when the origin's crate root cannot be read.
pub fn defining_crate(
    workspace: &Workspace<'_>,
    origin: &destination::Destination,
    path: &str,
) -> Result<Option<String>> {
    let segments: Vec<&str> = path.split("::").collect();
    if segments.is_empty() {
        return Ok(None);
    }

    let head = segments[0];
    if head != origin.extern_name {
        return Ok(Some(head.to_string()));
    }

    let module = segments
        .get(1)
        .ok_or_else(|| malformed(format!("`{path}` names the crate but no module inside it")))?;

    defining_module_in_crate(workspace, origin, module)
}

/// Whether `module` is defined in `origin` itself, or re-exported from another crate.
///
/// `None` when the origin's own sources define it; `Some(extern_name)` when a `pub use` brings it
/// in — by a re-export in the crate root, by a crate-root facade of the destination, or by a module
/// file that is nothing but a forwarding address.
fn defining_module_in_crate(
    workspace: &Workspace<'_>,
    origin: &destination::Destination,
    module: &str,
) -> Result<Option<String>> {
    let lib = format!("{}/src/lib.rs", origin.dir);
    let text = workspace.read(&lib)?;

    if let Some(re_export) = re_export_target(&text, module) {
        return Ok(Some(re_export).filter(|named| !is_a_module_of_the_root(&text, named)));
    }

    if manifest_edits::module_declaration(&text, module).is_some() {
        return Ok(forwarded_by_the_module_file(workspace, origin, module));
    }

    crate_root_facade_forwarding(workspace, origin, &text, module)
}

/// The crate a crate-root glob facade — `pub use <crate>::*;` — forwards `module` to, confirmed by
/// `<crate>`'s own root declaring it.
///
/// A glob names nothing, so the root alone cannot say what it forwards; the crate it names has to
/// be read. The crate is found where the origin's manifest says it is, by the `path` of the
/// dependency of that name — a facade for a crate the origin does not depend on by path is not one
/// this can follow.
fn crate_root_facade_forwarding(
    workspace: &Workspace<'_>,
    origin: &destination::Destination,
    root_text: &str,
    module: &str,
) -> Result<Option<String>> {
    let manifest = workspace.read(&format!("{}/Cargo.toml", origin.dir))?;

    for path in use_paths(root_text) {
        let Some(crate_named) = path
            .strip_suffix("::*")
            .filter(|prefix| !prefix.contains("::"))
            .and_then(extern_crate_of_use_path)
        else {
            continue;
        };
        let Some(declared) =
            manifest_edits::dependency_line_from_either_table(&manifest, &crate_named)
        else {
            continue;
        };
        let Some(relative) = manifest_edits::declared_path(&declared) else {
            continue;
        };

        let dependency_dir = manifest_edits::normalized(&format!("{}/{relative}", origin.dir));
        let dependency_root = library_root_of(workspace, &dependency_dir);
        let declares_it = workspace
            .read(&dependency_root)
            .is_ok_and(|text| manifest_edits::module_declaration(&text, module).is_some());
        if declares_it {
            return Ok(Some(crate_named));
        }
    }
    Ok(None)
}

/// The library root of the crate in `dir`: its manifest's `[lib] path`, or cargo's default
/// `src/lib.rs` when the manifest declares none.
fn library_root_of(workspace: &Workspace<'_>, dir: &str) -> String {
    let manifest = workspace
        .read(&format!("{dir}/Cargo.toml"))
        .unwrap_or_default();
    let relative = manifest_edits::lib_path(&manifest).unwrap_or("src/lib.rs");
    manifest_edits::normalized(&format!("{dir}/{relative}"))
}

/// The crate a declared module's own file does nothing but forward to.
///
/// A `mod` line in the crate root is not proof that the crate defines anything:
/// `packages/tddy-daemon/src/config.rs` is a doc comment and `pub use tddy_daemon_kernel::config::*;`,
/// declared by the root as `pub mod config;`. Reading the root alone answers "the daemon defines
/// it", and a test re-pointed on that answer goes on naming the crate the carving was supposed to
/// take it out of.
///
/// Only the whole-file shape counts: one `pub use <crate>::<module>::*;` and nothing else. A file
/// that forwards *and* declares something of its own is a module of this crate with a re-export in
/// it, and calling the other crate its home would send a dependency to a crate holding half of what
/// the caller names. A partial re-export — a group, or a single item — is the same story.
fn forwarded_by_the_module_file(
    workspace: &Workspace<'_>,
    origin: &destination::Destination,
    module: &str,
) -> Option<String> {
    let text = module_file(workspace, origin, module)?;
    let items = items_of(&text);
    let [only] = items.as_slice() else {
        return None;
    };

    let forwarded = only
        .strip_prefix("pub use ")?
        .trim()
        .strip_suffix(';')?
        .trim()
        .strip_suffix("::*")?;
    let (crate_named, forwarded_module) = forwarded.split_once("::")?;

    (forwarded_module == module).then(|| crate_named.to_string())
}

/// A declared module's own file, as either shape Rust 2018 allows it to take.
fn module_file(
    workspace: &Workspace<'_>,
    origin: &destination::Destination,
    module: &str,
) -> Option<String> {
    workspace
        .read(&format!("{}/src/{module}.rs", origin.dir))
        .or_else(|_| workspace.read(&format!("{}/src/{module}/mod.rs", origin.dir)))
        .ok()
}

/// The lines of a file that declare something, with its documentation and attributes left out.
///
/// What is being asked is whether a file holds *only* a re-export, so everything that is not an
/// item has to stop counting — otherwise the shim's own `//!` line makes it look like a module with
/// contents.
fn items_of(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//") && !line.starts_with('#'))
        .collect()
}

/// The extern crate a `pub use` in `text` re-exports `module` from, if any.
fn re_export_target(text: &str, module: &str) -> Option<String> {
    use_paths(text)
        .into_iter()
        .find(|path| re_exports(path, module))
        .and_then(|path| extern_crate_of_use_path(&path))
}

/// Whether `head`, the first segment of a `use` in the crate root `text`, is a module there: one the root
/// declares, or one another `use` brings in. Rust 2018 reads it as that module, not as a crate. What is
/// passed on from it is reached at this crate's root: where the module comes from another crate, that
/// crate need not have the item at its own root.
fn is_a_module_of_the_root(text: &str, head: &str) -> bool {
    manifest_edits::module_declaration(text, head).is_some()
        || re_export_target(text, head).is_some_and(|from| from != head)
}

/// The path of every `use` and `pub use` in a file, each read whole.
///
/// A declaration is not a line. Both facades in this workspace are braced groups spread over
/// several lines, and the first of those lines — `pub use tddy_session_lifecycle::{` — names no
/// member at all: read a line at a time, a group of forty re-exports looks like a re-export of
/// nothing, and every module in it is reported as defined by the crate that merely passes it on.
/// So a declaration is accumulated to the `;` that ends it before anything is matched against it.
fn use_paths(text: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut opened: Option<String> = None;

    for line in text.lines() {
        // A trailing `//` comment is not part of the path, and left in it would swallow the `;`
        // this scan ends a declaration on.
        let trimmed = line.split("//").next().unwrap_or_default().trim();
        let continued = opened.take();
        let fragment = match continued {
            Some(_) => trimmed,
            None => match trimmed
                .strip_prefix("pub use ")
                .or_else(|| trimmed.strip_prefix("use "))
            {
                Some(rest) => rest,
                None => continue,
            },
        };

        let declaration = match continued {
            Some(started) => format!("{started} {fragment}"),
            None => fragment.to_string(),
        };
        match declaration.trim_end().strip_suffix(';') {
            Some(path) => paths.push(path.trim().to_string()),
            None => opened = Some(declaration),
        }
    }
    paths
}

/// Whether a `use` path brings `module` into the crate writing it.
fn re_exports(path: &str, module: &str) -> bool {
    match group_members(path) {
        Some(members) => members.split(',').any(|member| arrives_as(member, module)),
        None => arrives_as(path, module),
    }
}

/// Whether one item of a `use` — a whole path, or one member of a group — arrives as `module`.
fn arrives_as(item: &str, module: &str) -> bool {
    let item = item.trim();
    let name = match item.split_once(" as ") {
        Some((_, alias)) => alias.trim(),
        None => item.rsplit("::").next().unwrap_or(item),
    };
    name == module
}

/// What a `use` path's braced group holds, when it has one.
fn group_members(path: &str) -> Option<&str> {
    let opened = path.find('{')?;
    let closed = path.rfind('}')?;
    (opened < closed).then(|| &path[opened + 1..closed])
}

/// The first segment of a `use` path — the crate it names.
///
/// `None` for a path rooted in the crate writing it: `crate`, `self` and `super` name no crate this
/// one could depend on, and reporting one of them as a defining crate would author a dependency
/// line on a keyword.
fn extern_crate_of_use_path(path: &str) -> Option<String> {
    let head = path.split("::").next()?.trim();
    let named = !matches!(head, "crate" | "self" | "super")
        && !head.is_empty()
        && head.chars().all(header::is_path_character);

    named.then(|| head.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::Overlay;

    /// One crate on disk: the root a test hands it, and whatever module files it writes.
    struct ACrate {
        directory: tempfile::TempDir,
    }

    /// A crate named `daemon` whose root says what the test needs it to say.
    fn a_crate_whose_root_declares(lib: &str) -> ACrate {
        let crate_under_test = ACrate {
            directory: tempfile::tempdir().expect("a temporary directory"),
        };
        crate_under_test
            .writing(
                "packages/daemon/Cargo.toml",
                "[package]\nname = \"daemon\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
            )
            .writing("packages/daemon/src/lib.rs", lib)
    }

    impl ACrate {
        /// The module file the crate root declares, with the text this test gives it.
        fn holding(self, module: &str, text: &str) -> Self {
            self.writing(&format!("packages/daemon/src/{module}.rs"), text)
        }

        /// Which crate defines what `daemon::<module>` reaches — `None` when this crate does.
        fn crate_defining(&self, module: &str) -> Option<String> {
            let overlay = Overlay::new();
            let workspace = Workspace {
                root: self.directory.path(),
                overlay: &overlay,
                fs: &tddy_fs_testing::DiskFs,
            };
            let origin = destination::Destination::read_on(
                &tddy_fs_testing::DiskFs,
                self.directory.path(),
                "packages/daemon",
            )
            .expect("the crate has a manifest");

            defining_crate(&workspace, &origin, &format!("daemon::{module}"))
                .expect("the crate root reads")
        }

        fn writing(self, relative: &str, text: &str) -> Self {
            let absolute = self.directory.path().join(relative);
            std::fs::create_dir_all(absolute.parent().expect("a parent directory"))
                .expect("the directory is created");
            std::fs::write(absolute, text).expect("the file is written");
            self
        }
    }

    /// The dependency's root is where its manifest says it is, not always `src/lib.rs`.
    #[test]
    fn follows_a_facade_to_a_dependency_whose_lib_path_is_not_the_default() {
        // Given a crate re-exporting `kernel::*`, where `kernel` roots its library at src/root.rs
        let daemon = a_crate_whose_root_declares("pub use kernel::*;\n")
            .writing(
                "packages/daemon/Cargo.toml",
                "[package]\nname = \"daemon\"\n\n[dependencies]\nkernel = { path = \"../kernel\" }\n",
            )
            .writing(
                "packages/kernel/Cargo.toml",
                "[package]\nname = \"kernel\"\n\n[lib]\npath = \"src/root.rs\"\n",
            )
            .writing("packages/kernel/src/root.rs", "pub mod config;\n");

        // When the crate defining `config` is asked for
        let defining = daemon.crate_defining("config");

        // Then it is the dependency
        assert_eq!(defining, Some("kernel".to_string()));
    }

    /// A re-export is a declaration, not a line.
    ///
    /// Every facade in this workspace is a braced group spread over several lines, and the line
    /// naming the crate — `pub use tddy_session_lifecycle::{` — names no member at all. Matched a
    /// line at a time, a group of forty re-exports looks like a re-export of nothing, and every
    /// module in it is reported as defined by the crate that merely passes it on.
    #[test]
    fn resolves_a_module_named_inside_a_multi_line_re_export_group() {
        // Given a crate root that re-exports three modules across three lines
        let daemon = a_crate_whose_root_declares(
            "//! The endpoint crate.\n\npub use session_lifecycle::{\n    action_service,\n    \
             base_sync_cache, connection_service,\n};\n",
        );

        // When the crate defining one of the group's members is asked for
        let defining = daemon.crate_defining("base_sync_cache");

        // Then it is the crate on the other side of the group
        assert_eq!(defining, Some("session_lifecycle".to_string()));
    }

    /// In `pub use rpc_families::DaemonRpcFamilies;` the first segment is a module of the crate writing
    /// it, which Rust 2018 looks for before it looks for a crate.
    #[test]
    fn an_item_passed_on_from_a_module_of_the_crate_itself_names_no_other_crate() {
        // Given a crate root passing on an item of a module it declares
        let daemon = a_crate_whose_root_declares(
            "pub mod rpc_families;\npub use rpc_families::DaemonRpcFamilies;\n",
        )
        .holding("rpc_families", "pub struct DaemonRpcFamilies;\n");

        // Then the item is the crate's own
        assert_eq!(daemon.crate_defining("DaemonRpcFamilies"), None);
    }

    /// The module may itself be a re-export: `cli_sessions` has the item inside a module, not at its
    /// root, so the crate's own root is where the item's short path leads.
    #[test]
    fn an_item_passed_on_from_a_re_exported_module_stays_at_the_crate_s_root() {
        // Given a crate root passing on an item of a module it re-exports
        let daemon = a_crate_whose_root_declares(
            "pub use cli_sessions::{session_manager, toolcall};\n\
             pub use session_manager::SessionManager;\n",
        );

        // Then the item is reached through the crate, and the module through the one defining it
        assert_eq!(daemon.crate_defining("SessionManager"), None);
        assert_eq!(
            daemon.crate_defining("session_manager"),
            Some("cli_sessions".to_string())
        );
    }

    /// `pub use async_trait::async_trait;` binds a name equal to its own crate's.
    #[test]
    fn an_item_named_like_its_crate_is_still_that_crate_s() {
        // Given a crate root passing on an item its crate is named after
        let daemon = a_crate_whose_root_declares(
            "pub use async_trait::async_trait;\npub use async_trait::Other;\n",
        );

        // Then both are the crate's
        assert_eq!(
            daemon.crate_defining("async_trait"),
            Some("async_trait".to_string())
        );
        assert_eq!(
            daemon.crate_defining("Other"),
            Some("async_trait".to_string())
        );
    }

    /// A `mod` line in the crate root is not proof that the crate defines anything.
    ///
    /// `packages/tddy-daemon/src/config.rs` is a doc comment and one glob re-export; the root
    /// declares it as `pub mod config;`. Reading the root alone answers "the daemon defines it",
    /// and a caller re-pointed on that answer goes on naming the crate it was moving away from.
    #[test]
    fn resolves_a_declared_module_whose_file_only_forwards_to_another_crate() {
        // Given a declared module that is nothing but a forwarding address
        let daemon = a_crate_whose_root_declares("//! The endpoint crate.\n\npub mod config;\n")
            .holding(
                "config",
                "//! Configuration, owned by the kernel.\npub use daemon_kernel::config::*;\n",
            );

        // When the crate defining it is asked for
        let defining = daemon.crate_defining("config");

        // Then it is the crate the file forwards to
        assert_eq!(defining, Some("daemon_kernel".to_string()));
    }

    /// The other half of the same question: a module with code in it stays where it is.
    ///
    /// Over-resolving is the worse failure. A module this crate really defines, sent to a crate
    /// that merely appears in its header, would move a caller's dependency to a crate that does not
    /// hold what it names.
    #[test]
    fn leaves_a_module_the_crate_itself_defines_unresolved() {
        // Given a declared module with contents of its own
        let daemon = a_crate_whose_root_declares(
            "//! The endpoint crate.\n\npub mod connection_service;\n",
        )
        .holding(
            "connection_service",
            "use daemon_kernel::config::DaemonConfig;\n\npub struct ConnectionService {\n  \
                     config: DaemonConfig,\n}\n",
        );

        // When the crate defining it is asked for
        let defining = daemon.crate_defining("connection_service");

        // Then the crate that declares it is the one that defines it
        assert_eq!(defining, None);
    }
}
