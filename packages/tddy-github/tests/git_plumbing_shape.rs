//! What `#carve` 6/11 delivers: git plumbing in `tddy-git`, and the GitHub REST client in the crate
//! that was always meant to own it.
//!
//! Two bodies of low-level plumbing sit in crates that have nothing to do with them, and `#carve`
//! 10/11 consumes both. `worktree.rs` is 1,606 production lines of `git` wrappers with **four**
//! session-aware functions bolted on — `setup_worktree_for_session`, its `_with_integration_base`
//! and `_with_optional_chain_base` variants, and
//! `resolve_persisted_worktree_integration_base_for_session` — and nothing else in the file names a
//! `tddy-core` symbol. Meanwhile 2,124 lines of GitHub REST live in a workflow-recipes crate while
//! `tddy-github` has no PR surface at all.
//!
//! These assertions read manifests and source, because "which crate owns this" is not a question the
//! type system answers once everything compiles.

use std::path::{Path, PathBuf};

fn package(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the packages directory")
        .join(name)
}

/// A manifest, or empty when the crate does not exist — for asserting that it exists.
fn manifest(name: &str) -> String {
    std::fs::read_to_string(package(name).join("Cargo.toml")).unwrap_or_default()
}

/// A manifest that must exist — for asserting what it does not contain, which an empty string
/// would satisfy vacuously.
fn required_manifest(name: &str) -> String {
    std::fs::read_to_string(package(name).join("Cargo.toml"))
        .unwrap_or_else(|err| panic!("`packages/{name}/Cargo.toml` could not be read: {err}"))
}

/// The modules a crate root declares: lines that, trimmed, are exactly `pub mod <name>;`.
fn declared_modules(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub mod "))
        .filter_map(|rest| rest.strip_suffix(';'))
        .map(str::to_string)
        .collect()
}

/// Everything before the first `#[cfg(test)]`.
fn production(text: &str) -> String {
    match text
        .lines()
        .position(|line| line.trim_start().starts_with("#[cfg(test)]"))
    {
        Some(at) => text.lines().take(at).collect::<Vec<_>>().join("\n"),
        None => text.to_string(),
    }
}

/// AC1 — `tddy-git` exists and depends on no workspace crate but the two leaf ports.
///
/// Plumbing that depends on (almost) nothing is plumbing anything can use. A `tddy-git` that
/// reached back into `tddy-core` would have moved the lines without moving the coupling. The
/// workspace edges it carries are `tddy-remote-shell` (#remote-shell 1/7) and `tddy-fs`
/// (#fs-port): the ports its remote worktree setup and its disk I/O run through, each dependent
/// on no workspace crate, so neither edge couples it to a session model or closes a cycle. `tddy-git-exec`
/// (#bazel-rust-2 git-seam) is the third leaf: the one place a `git` process is started, with no workspace dependency.
/// `tddy-workspace-bins` (#bazel-rust-2 git-stub-local) is the fourth, and a dev-dependency only: it
/// names the stub git binary its tests run against, with no workspace dependency of its own.
/// `tddy-ssh-key-login-run` (#flat-api 8/9) is the fifth: the POSIX shell quoting `ssh_exec`
/// re-exports, a library part of `tddy-ssh-key` with no dependency at all.
/// `tddy-git-contract` (#flat-t4 17) is the sixth: `tddy-git`'s own `GitPlumbing` port. It is not
/// dependency-free: it names `tddy-fs-contract` and `tddy-git-exec-contract`, so its manifest is
/// held to exactly those two, and each of them to no workspace crate at all.
#[test]
fn tddy_git_depends_on_no_workspace_crate_but_the_leaf_ports() {
    // Given the new crate's manifest
    let text = manifest("tddy-git");

    // Then it exists
    assert!(
        !text.is_empty(),
        "`packages/tddy-git` has no manifest — the crate does not exist yet"
    );

    // And names no workspace crate but the leaf ports
    let beyond = workspace_deps_beyond(
        &text,
        &[
            "tddy-remote-shell",
            "tddy-fs",
            "tddy-git-exec",
            "tddy-workspace-bins",
            "tddy-ssh-key-login-run",
            "tddy-git-contract",
        ],
    );
    assert!(
        beyond.is_empty(),
        "`tddy-git` depends on workspace crates other than the leaf ports: {beyond:?}"
    );

    // And its port names nothing but the two contracts, which name no workspace crate
    for (port, allowed) in [
        (
            "tddy-git/contract",
            &["tddy-fs-contract", "tddy-git-exec-contract"][..],
        ),
        ("tddy-fs/contract", &[][..]),
        ("tddy-git-exec/contract", &[][..]),
    ] {
        let port_manifest = required_manifest(port);
        let beyond = workspace_deps_beyond(&port_manifest, allowed);
        assert!(
            beyond.is_empty(),
            "`{port}` depends on workspace crates that keep it from being a leaf port: {beyond:?}"
        );
    }
}

/// The manifest lines naming a workspace crate that starts with none of `allowed`.
fn workspace_deps_beyond<'a>(manifest: &'a str, allowed: &[&str]) -> Vec<&'a str> {
    manifest
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("tddy-"))
        .filter(|line| !allowed.iter().any(|name| line.starts_with(name)))
        .collect()
}

/// AC1 — nothing in `tddy-git` knows what a session is.
///
/// The seam is exact: four functions stay behind, and `worktree.rs` drops from 1,606 production lines
/// to 428.
#[test]
fn tddy_git_holds_nothing_session_aware() {
    // Given every source file of the new crate
    let source = package("tddy-git").join("src");
    assert!(
        source.exists(),
        "`packages/tddy-git/src` does not exist yet"
    );

    // When each is searched for the session model
    let reaching: Vec<String> = std::fs::read_dir(&source)
        .expect("the source directory")
        .filter_map(Result::ok)
        .filter(|entry| {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            production(&text).contains("Changeset")
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();

    // Then none of them does
    assert!(
        reaching.is_empty(),
        "these name the session model and belong in `tddy-session-worktree`: {reaching:?}"
    );
}

/// The session-aware worktree module. It was `tddy-core::worktree` when this node landed; `#carve`
/// 12 moved it, unchanged, into `tddy-session-worktree`.
fn session_worktree_source() -> String {
    std::fs::read_to_string(package("tddy-session-worktree").join("src/worktree.rs"))
        .expect("tddy-session-worktree/src/worktree.rs")
}

/// AC2 — the session-aware layer stays with the session model, in `tddy-session-worktree`.
#[test]
fn the_session_worktree_module_keeps_the_session_aware_layer() {
    // Given the module after the split
    let text = session_worktree_source();

    // When its production part is taken
    let production = production(&text);

    // Then the session-aware layer is still there
    assert!(
        production.contains("setup_worktree_for_session"),
        "the session-aware layer was moved out; it belongs in `tddy-session-worktree`"
    );
}

/// AC4 — `tddy-github` owns the PR REST surface.
///
/// Three modules moved here: `github_rest_common` and `pr_api` — the renamed
/// `orchestrate_pr_stack/github.rs` — and, at the carve, `github_pr`. `#flat-api` 7/9 later moved
/// `github_pr` on to `tddy-tools`, the MCP server that serves it; the other two stay. Only a
/// `pub mod` declaration counts; a comment naming the module does not.
#[test]
fn tddy_github_owns_the_pull_request_surface() {
    // Given the crate's own module root
    let lib = std::fs::read_to_string(package("tddy-github").join("src/lib.rs"))
        .expect("tddy-github/src/lib.rs");

    // When its module declarations are read
    let declared = declared_modules(&lib);
    let missing: Vec<&str> = ["github_rest_common", "pr_api"]
        .into_iter()
        .filter(|module| !declared.iter().any(|name| name == module))
        .collect();

    // Then it publishes the two modules of the REST client that stayed
    assert!(
        missing.is_empty(),
        "`tddy-github` does not publish these, so the REST client has not moved: {missing:?}"
    );
}

/// AC4 — `tddy-tools`, the MCP server that serves the GitHub PR tools, owns `github_pr`.
#[test]
fn tddy_tools_owns_the_github_pr_helpers() {
    // Given the MCP server crate's module root
    let lib = std::fs::read_to_string(package("tddy-tools").join("src/lib.rs"))
        .expect("tddy-tools/src/lib.rs");

    // When its module declarations are read
    let declared = declared_modules(&lib);

    // Then the PR helpers are published there
    assert!(
        declared.iter().any(|name| name == "github_pr"),
        "`tddy-tools` does not publish `github_pr`, so the PR helpers have not moved"
    );
}

/// AC6 — the move adds no dependency that could close a cycle.
///
/// The origin crate is the one that can close a cycle: it keeps facades at the old paths, so it
/// depends on `tddy-github`. An edge back the other way would make the pair mutually dependent.
///
/// `tddy-core` is deliberately **not** on this list. `orchestrate_pr_stack/github.rs` states
/// `tddy_core::WorkflowError` in sixteen production signatures, including every method of the
/// public `GithubPrApi` trait, so the client cannot move without that edge. It closes no cycle:
/// `tddy-core` does not depend on `tddy-github`, directly or transitively.
#[test]
fn tddy_github_gains_no_dependency_on_the_crate_the_client_left() {
    // Given its manifest
    let text = required_manifest("tddy-github");

    // Then it does not depend on the crate the client left
    assert!(
        !text.contains("tddy-workflow-recipes"),
        "`tddy-github` gained a dependency on `tddy-workflow-recipes`, which holds the facades \
         pointing here — the two crates would depend on each other"
    );
}
