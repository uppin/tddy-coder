//! A warm rust-analyzer index, served as `code_index.CodeIndexService`.
//!
//! This crate owns `proto/code_index.proto`, serves it, and publishes its coordinate. It exists
//! because `tddy-tools restructure` builds a `TaskRegistry` and an `LspRegistry` per invocation and
//! drops both on exit, so every run pays a full crate-graph load — six to ten minutes on a
//! workspace this size, once per retry of an iterative carve.
//!
//! The index is held per workspace root, in the shape `tddy_lsp::LspRegistry` already provides:
//! keyed by `(root, language)`, lazily started, reaped when idle, respawned when its task dies. One
//! process therefore serves several worktrees, and every request names the root it means.
//!
//! Two lifetimes, one implementation. With no transport argument the binary runs a single operation
//! against the generated service trait **in process** — prost structs in, prost structs out, no
//! encode/decode — and exits with a status. With `--grpc` and/or `--stdio` it serves that same
//! implementation and stays alive. There is one code path, not two that must be kept in step.

mod activity;
pub mod analyze;
mod apply;
mod graph;
pub mod index;
mod navigation;
pub mod operations;
mod plan_flush;
mod plan_upkeep;
pub mod queries;
pub mod readiness;
pub mod service;
pub mod status;
mod symbols;
mod tree_changes;
mod warm;
mod watch_root;

pub use service::{
    build_code_index_entry, build_code_index_entry_with_supports, CodeIndexPorts,
    CodeIndexServiceImpl, EventStream,
};
/// The registry [`serves_workspace`] asks, re-exported so a caller that holds only this crate — the
/// session tools' index-backed executor — can be handed the host's (`#reshape`
/// extension-language-server, R7).
pub use tddy_code_restructuring::SupportRegistry;

pub mod proto {
    /// The canonical message types, the `tddy-rpc` service trait and server, and the tonic adapter
    /// that delegates one implementation of that trait to the gRPC server trait below.
    pub mod code_index {
        include!(concat!(env!("OUT_DIR"), "/code_index.rs"));
    }

    /// The tonic gRPC server and client, over the same message types via `extern_path`.
    pub mod tonic_code_index {
        #![allow(unused_imports, clippy::all)]
        include!(concat!(env!("OUT_DIR"), "/tonic_code_index/code_index.rs"));
    }
}

/// The coordinate a client addresses this service at.
///
/// It lives in this crate rather than in `tddy-service` because this crate owns
/// `code_index.proto`, is the only crate that serves it, and is a dependency of every caller that
/// addresses it — the rule `tddy-terminal-rpc` states for `TERMINAL_SESSION_SERVICE`. Only
/// coordinates whose served and addressed ends sit in different crates belong in the shared
/// catalog.
pub const CODE_INDEX_SERVICE: &str = "code_index.CodeIndexService";

/// The manifest whose presence at a root makes it a Rust workspace — the one kind of root this
/// index serves.
pub const RUST_WORKSPACE_MANIFEST: &str = "Cargo.toml";

/// The file that makes a tree a Bazel workspace.
pub const BAZEL_MODULE_FILE: &str = "MODULE.bazel";

/// Whether `root` is a Rust workspace this index can serve: it has a [`RUST_WORKSPACE_MANIFEST`]
/// at its top, or a [`BAZEL_MODULE_FILE`] that depends on rules_rust. Callers ask before warming a
/// root or dialling the index daemon for it.
#[must_use]
pub fn is_rust_workspace(fs: &dyn tddy_fs_contract::Fs, root: &std::path::Path) -> bool {
    fs.metadata_follow(&root.join(RUST_WORKSPACE_MANIFEST))
        .is_ok_and(|manifest| manifest.kind == tddy_fs_contract::FsKind::File)
        || builds_rust_with_bazel(fs, root)
}

/// Whether `root` is a Bazel workspace that builds Rust: its module depends on rules_rust, which is
/// also what describes it to rust-analyzer.
fn builds_rust_with_bazel(fs: &dyn tddy_fs_contract::Fs, root: &std::path::Path) -> bool {
    fs.read_to_string(&root.join(BAZEL_MODULE_FILE))
        .is_ok_and(|module| module.contains("rules_rust"))
}

/// Whether this index can serve `root`: a Rust workspace ([`is_rust_workspace`]), or a tree holding
/// a file one of `supports` claims whose support launches a server — an extension-only worktree
/// whose language has a configured server (`#reshape` extension-language-server, R7). The
/// predicate a caller asks in place of [`is_rust_workspace`] before warming a root or reporting it
/// has no index.
///
/// `supports` is the host's registry of extension languages, `None` when it registered none —
/// then only a Rust workspace is served, exactly as before extensions existed, and no tree is
/// walked. (`SupportRegistry` exposes no way to ask whether it holds any support beyond Rust, so
/// "none registered" is the absence of a registry.)
///
/// Walks the tree for a claimed file, skipping `.git` and `target`; a support with no server
/// (outline only) never makes a root servable.
#[must_use]
pub fn serves_workspace(
    fs: &dyn tddy_fs_contract::Fs,
    root: &std::path::Path,
    supports: Option<&tddy_code_restructuring::SupportRegistry>,
) -> bool {
    // Today's answer stays reachable while the walk is a contract: a Rust worktree is served, and
    // with no extension language registered nothing else is.
    if is_rust_workspace(fs, root) {
        return true;
    }
    let Some(supports) = supports else {
        return false;
    };
    holds_a_file_a_server_serves_on(fs, root, supports)
}

/// The languages whose servers a warm of `root` starts: Rust alone for a Rust workspace
/// ([`is_rust_workspace`]) — an extension language's server starting later, on the first request
/// about one of its files — otherwise every language of `supports` with a server whose files the
/// tree holds, and none for a tree this index does not serve ([`serves_workspace`]).
///
/// Walks the tree as [`serves_workspace`] does, skipping `.git` and `target`; a support with no
/// server (outline only) names no language, and a stray `.rs` file without a manifest names no Rust.
#[must_use]
pub fn languages_served_at(
    fs: &dyn tddy_fs_contract::Fs,
    root: &std::path::Path,
    supports: Option<&tddy_code_restructuring::SupportRegistry>,
) -> Vec<tddy_lsp::LanguageId> {
    if is_rust_workspace(fs, root) {
        return vec![tddy_lsp::LanguageId::RUST];
    }
    let Some(supports) = supports else {
        return Vec::new();
    };
    let mut languages = Vec::new();
    // The visitor never breaks, so the walk always completes.
    let _ = walk_files_on(fs, root, &mut |path| {
        if let Some(language) = extension_language_with_a_server(supports, path) {
            if !languages.contains(&language) {
                languages.push(language);
            }
        }
        std::ops::ControlFlow::Continue(())
    });
    languages
}

/// Directories the walk of [`serves_workspace`] does not enter.
const NOT_WALKED: [&str; 2] = [".git", "target"];

/// Whether a file under `root` is claimed by a support other than Rust's that launches a server.
/// Rust is served by its manifest alone, so a stray `.rs` file does not make a tree servable.
fn holds_a_file_a_server_serves_on(
    fs: &dyn tddy_fs_contract::Fs,
    root: &std::path::Path,
    supports: &tddy_code_restructuring::SupportRegistry,
) -> bool {
    walk_files_on(fs, root, &mut |path| {
        if extension_language_with_a_server(supports, path).is_some() {
            std::ops::ControlFlow::Break(())
        } else {
            std::ops::ControlFlow::Continue(())
        }
    })
    .is_break()
}

/// The language other than Rust whose support claims `path` and launches a server, if any. Rust is
/// served by its manifest alone, so a stray `.rs` file names no language.
fn extension_language_with_a_server(
    supports: &tddy_code_restructuring::SupportRegistry,
    path: &std::path::Path,
) -> Option<tddy_lsp::LanguageId> {
    supports
        .support_of(path)
        .filter(|support| support.id() != &tddy_lsp::LanguageId::RUST && support.launch().is_some())
        .map(|support| support.id().clone())
}

/// Visits every file under `root`, skipping [`NOT_WALKED`] directories, until `visit` breaks.
fn walk_files_on(
    fs: &dyn tddy_fs_contract::Fs,
    root: &std::path::Path,
    visit: &mut dyn FnMut(&std::path::Path) -> std::ops::ControlFlow<()>,
) -> std::ops::ControlFlow<()> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        // A directory that cannot be read holds nothing this walk can see.
        let Ok(entries) = fs.read_dir(&dir) else {
            continue;
        };
        for path in entries {
            let Ok(metadata) = fs.metadata(&path) else {
                continue;
            };
            let kind = metadata.kind;
            if kind == tddy_fs_contract::FsKind::Dir {
                if !NOT_WALKED
                    .iter()
                    .any(|name| path.file_name() == Some(std::ffi::OsStr::new(name)))
                {
                    pending.push(path);
                }
            } else if kind == tddy_fs_contract::FsKind::File {
                visit(&path)?;
            }
        }
    }
    std::ops::ControlFlow::Continue(())
}

/// [`host_supports_launching`] with the built-in Rust support launching `rust-analyzer` from `PATH`.
pub fn host_supports(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> anyhow::Result<SupportRegistry> {
    let rust =
        tddy_code_restructuring::backends::rust::RustSupport::new(std::sync::Arc::clone(&fs));
    host_supports_launching(fs, rust)
}

/// The languages a host routes: `rust` as the built-in, then every Zed extension installed under
/// `<tddy data dir>/extensions` (`TDDY_DATA_DIR`, else `$HOME/.tddy`), each grammar that does not
/// load logged once, by name, and leaving the other languages working (`#reshape`
/// extension-outline, R8; extension-language-server, R7).
///
/// The one place both this crate's binary and `tddy-daemon` build their registry, so the index
/// daemon and the session level — `serves_workspace`, the warm-up, the executor's availability —
/// agree on which worktrees have an index. Its [`SupportRegistry::allow_list`] is what the
/// language-server registry is built from.
pub fn host_supports_launching(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    rust: tddy_code_restructuring::backends::rust::RustSupport,
) -> anyhow::Result<SupportRegistry> {
    host_languages_launching(fs, rust).map(|host| host.supports)
}

/// The languages a host routes, and the installed extension languages among them that `verify`
/// judges beyond Rust.
pub struct HostLanguages {
    /// The built-in Rust support, then every installed extension's languages.
    pub supports: SupportRegistry,
    /// The installed extension languages, sharing `supports`' grammar store.
    pub extensions: Vec<tddy_zed_extensions::ExtensionSupport>,
}

/// [`host_supports_launching`], and the installed extension languages themselves beside the
/// registry that holds them: what [`CodeIndexServiceImpl::with_verified_languages`] verifies the
/// changed files of (`#reshape` extension-code-actions, R5). Loaded once, so the registry and the
/// verifies share one grammar store.
pub fn host_languages_launching(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    rust: tddy_code_restructuring::backends::rust::RustSupport,
) -> anyhow::Result<HostLanguages> {
    use tddy_zed_extensions::InstalledExtensions;
    let mut supports = SupportRegistry::with_builtin_rust(rust);
    let loaded =
        supports.register_installed(fs, &tddy_zed_extensions::ExtensionsDir::resolve()?)?;
    for failure in &loaded.failures {
        log::error!(target: "tddy_index_daemon::supports", "{failure}");
    }
    Ok(HostLanguages {
        supports,
        extensions: loaded.supports,
    })
}

/// The proto's file-descriptor set, so a host can merge this service into gRPC reflection without
/// re-parsing the schema.
pub static CODE_INDEX_DESCRIPTOR_BYTES: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/code_index_descriptors.bin"));

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use tddy_code_restructuring::{
        LanguageBackend, LanguageSupport, ServerHandle, SupportRegistry,
    };
    use tddy_lsp::{LanguageId, LaunchSpec};

    /// A support claiming files by suffix, launching `launch` — a stand-in for an installed
    /// extension's, so this predicate is pinned without loading a grammar.
    struct ASupport {
        id: LanguageId,
        suffix: &'static str,
        launch: Option<LaunchSpec>,
    }

    impl LanguageSupport for ASupport {
        fn id(&self) -> &LanguageId {
            &self.id
        }

        fn claims(&self, path: &Path) -> bool {
            path.to_string_lossy().ends_with(self.suffix)
        }

        fn launch(&self) -> Option<LaunchSpec> {
            self.launch.clone()
        }

        fn workspace_root(&self, _file: &Path, root: &Path) -> Result<PathBuf, tddy_lsp::LspError> {
            Ok(root.to_path_buf())
        }

        fn backend(&self, _server: ServerHandle<'_>, _root: &Path) -> Box<dyn LanguageBackend> {
            unreachable!("the predicate builds no backend")
        }
    }

    fn supports_of(support: ASupport) -> SupportRegistry {
        let mut supports = SupportRegistry::new();
        supports.register(Box::new(support));
        supports
    }

    fn a_toml_support_launching(launch: Option<LaunchSpec>) -> ASupport {
        ASupport {
            id: LanguageId::new("demo-toml"),
            suffix: ".toml",
            launch,
        }
    }

    /// A tree with no `Cargo.toml`, holding `config/app.toml` and a `target/` the walk skips.
    fn an_extension_only_tree() -> tempfile::TempDir {
        let tree = tempfile::tempdir().expect("a temporary tree");
        std::fs::create_dir_all(tree.path().join("config")).expect("config dir");
        std::fs::write(tree.path().join("config/app.toml"), "[server]\n").expect("a toml file");
        tree
    }

    #[test]
    fn a_bazel_workspace_that_builds_rust_is_a_rust_workspace_with_no_manifest_at_its_top() {
        // Given a module that depends on rules_rust, and one that does not
        let rust = tempfile::tempdir().expect("a tree");
        std::fs::write(
            rust.path().join(BAZEL_MODULE_FILE),
            "bazel_dep(name = \"rules_rust\", version = \"0.75.0\")\n",
        )
        .expect("the module file");
        let other = tempfile::tempdir().expect("a tree");
        std::fs::write(
            other.path().join(BAZEL_MODULE_FILE),
            "module(name = \"docs\")\n",
        )
        .expect("the module file");

        // When each is asked about
        let served = (
            is_rust_workspace(&tddy_fs_testing::DiskFs, rust.path()),
            is_rust_workspace(&tddy_fs_testing::DiskFs, other.path()),
        );

        // Then only the first is one
        assert_eq!(served, (true, false));
    }

    #[test]
    fn a_tree_whose_files_a_server_launching_support_claims_is_served() {
        // Given an extension-only tree, and a support with a server that claims its TOML file
        let tree = an_extension_only_tree();
        let supports = supports_of(a_toml_support_launching(Some(LaunchSpec::new(
            "/opt/fake-ls",
        ))));

        // When the index is asked whether it serves the tree
        let served = (
            is_rust_workspace(&tddy_fs_testing::DiskFs, tree.path()),
            serves_workspace(&tddy_fs_testing::DiskFs, tree.path(), Some(&supports)),
        );

        // Then it is no Rust workspace, and served all the same
        assert_eq!(served, (false, true));
    }

    #[test]
    fn a_tree_claimed_only_by_a_support_without_a_server_is_not_served() {
        // Given an extension-only tree, and an outline-only support claiming its TOML file
        let tree = an_extension_only_tree();
        let supports = supports_of(a_toml_support_launching(None));

        // When the index is asked whether it serves the tree
        let served = serves_workspace(&tddy_fs_testing::DiskFs, tree.path(), Some(&supports));

        // Then it is not: there is no server to hold it
        assert!(!served, "an outline-only language made the tree servable");
    }

    #[test]
    fn a_rust_workspace_is_served_with_no_supports() {
        // Given a tree with a Cargo manifest, and no supports beyond Rust
        let tree = tempfile::tempdir().expect("a temporary tree");
        std::fs::write(tree.path().join(RUST_WORKSPACE_MANIFEST), "[workspace]\n")
            .expect("a manifest");

        // When the index is asked whether it serves the tree
        let served = serves_workspace(&tddy_fs_testing::DiskFs, tree.path(), None);

        // Then it is, as it always was
        assert!(served, "a Rust workspace stopped being served");
    }

    /// A tree with a Cargo manifest and a Rust source file.
    fn a_rust_workspace() -> tempfile::TempDir {
        let tree = tempfile::tempdir().expect("a temporary tree");
        std::fs::write(tree.path().join(RUST_WORKSPACE_MANIFEST), "[workspace]\n")
            .expect("a manifest");
        std::fs::create_dir_all(tree.path().join("src")).expect("src dir");
        std::fs::write(tree.path().join("src/lib.rs"), "pub fn f() {}\n").expect("a source file");
        tree
    }

    fn a_toml_support_with_a_server() -> SupportRegistry {
        supports_of(a_toml_support_launching(Some(LaunchSpec::new(
            "/opt/fake-ls",
        ))))
    }

    #[test]
    fn a_rust_workspace_is_served_by_rust_analyzer_alone_even_holding_an_extension_file() {
        // Given a Rust workspace that also holds a TOML file a support with a server claims
        let tree = a_rust_workspace();
        std::fs::write(tree.path().join("rustfmt.toml"), "edition = \"2021\"\n")
            .expect("a toml file");
        let supports = a_toml_support_with_a_server();

        // When the index is asked which languages a warm of the tree starts
        let languages = languages_served_at(&tddy_fs_testing::DiskFs, tree.path(), Some(&supports));

        // Then it is Rust alone: the TOML server waits for a request about a TOML file
        assert_eq!(languages, vec![LanguageId::RUST]);
    }

    #[test]
    fn an_extension_only_tree_is_served_by_its_language_s_server_alone() {
        // Given a tree with no Cargo manifest, holding a TOML file a support with a server claims
        let tree = an_extension_only_tree();
        let supports = a_toml_support_with_a_server();

        // When the index is asked which languages a warm of the tree starts
        let languages = languages_served_at(&tddy_fs_testing::DiskFs, tree.path(), Some(&supports));

        // Then it is that language alone, and never Rust
        assert_eq!(languages, vec![LanguageId::new("demo-toml")]);
    }

    #[test]
    fn a_tree_claimed_only_by_a_support_without_a_server_is_served_by_none() {
        // Given an extension-only tree, and an outline-only support claiming its TOML file
        let tree = an_extension_only_tree();
        let supports = supports_of(a_toml_support_launching(None));

        // When the index is asked which languages a warm of the tree starts
        let languages = languages_served_at(&tddy_fs_testing::DiskFs, tree.path(), Some(&supports));

        // Then it is none: there is no server to start
        assert_eq!(languages, Vec::<LanguageId>::new());
    }

    #[test]
    fn a_stray_rust_file_without_a_cargo_manifest_gets_no_rust_analyzer() {
        // Given a tree holding a `.rs` file but no Cargo manifest
        let tree = tempfile::tempdir().expect("a temporary tree");
        std::fs::write(tree.path().join("script.rs"), "fn main() {}\n").expect("a rust file");

        // When the index is asked which languages a warm of the tree starts
        let languages = languages_served_at(
            &tddy_fs_testing::DiskFs,
            tree.path(),
            Some(&a_toml_support_with_a_server()),
        );

        // Then it is none: rust-analyzer serves a workspace, not a file
        assert_eq!(languages, Vec::<LanguageId>::new());
    }

    #[test]
    fn files_under_target_and_git_do_not_make_a_language_served() {
        // Given a tree whose only TOML files sit under `target/` and `.git/`
        let tree = tempfile::tempdir().expect("a temporary tree");
        for dir in ["target", ".git"] {
            std::fs::create_dir_all(tree.path().join(dir)).expect("a skipped dir");
            std::fs::write(tree.path().join(dir).join("config.toml"), "[x]\n")
                .expect("a toml file");
        }

        // When the index is asked which languages a warm of the tree starts
        let languages = languages_served_at(
            &tddy_fs_testing::DiskFs,
            tree.path(),
            Some(&a_toml_support_with_a_server()),
        );

        // Then it is none: build output and git's own files are not the tree's code
        assert_eq!(languages, Vec::<LanguageId>::new());
    }

    #[test]
    fn a_tree_with_no_cargo_manifest_is_not_served_while_no_extension_language_is_registered() {
        // Given an extension-only tree, and a host that registered no extension language
        let tree = an_extension_only_tree();

        // When the index is asked whether it serves the tree
        let served = serves_workspace(&tddy_fs_testing::DiskFs, tree.path(), None);

        // Then it is not, as before extensions existed
        assert!(
            !served,
            "a non-Rust tree was served with no extension language registered"
        );
    }
}
