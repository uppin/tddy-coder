//! A move that creates a Cargo crate adds it to the lists of crates the root build file keeps.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

/// A root build file with the three lists: the crates under `packages/`, what cargo reads of every
/// crate, and the packages the flat-dependency guard reads.
const LISTS: &str = r#"_ON_BAZEL = [
    "alpha",
    # A note about what follows it.
    "omega",
]

filegroup(
    name = "another",
    srcs = [
        "Cargo.toml",
    ],
)

filegroup(
    name = "workspace-cargo-files",
    srcs = [
        "Cargo.toml",
        "//packages/alpha/records:alpha-records-cargo-files",
        "//packages/omega/rules:omega-rules-cargo-files",
    ] + ["//packages/%s:%s-cargo-files" % (name, name) for name in _ON_BAZEL],
)

FLAT_DEPENDENCY_PACKAGES = _ON_BAZEL + [
    "alpha/api",
    "omega/rules",
]
"#;

fn a_move_creating(to: &str, name: &str) -> String {
    format!(
        r#"{{"op":"move_module_to_crate","anchor":{{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"}},"to":"{to}","name":"{name}","reexport":"none"}}"#
    )
}

fn a_workspace_whose_root_reads(build: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .whose_moving_module_reads("pub struct Prompt;\n")
        .with("BUILD.bazel", build)
}

#[test]
fn a_crate_under_packages_joins_the_list_every_other_is_made_from() {
    // Given a move that creates a crate directly under `packages/`
    let workspace = a_workspace_whose_root_reads(LISTS);

    // Then it is listed once, in order, where both other lists take it from
    assert_eq!(
        workspace.reading_after(&a_move_creating("packages/beta", "beta"), "BUILD.bazel"),
        LISTS.replacen("    \"alpha\",\n", "    \"alpha\",\n    \"beta\",\n", 1)
    );
}

#[test]
fn a_part_of_a_crate_joins_both_lists_beside_the_crate_s_other_parts() {
    // Given a move that creates a crate below another's directory
    let workspace = a_workspace_whose_root_reads(LISTS);

    // Then the guard reads it, and its files are among those cargo reads
    assert_eq!(
        workspace.reading_after(
            &a_move_creating("packages/alpha/files", "alpha-files"),
            "BUILD.bazel"
        ),
        LISTS
            .replace(
                "records-cargo-files\",\n",
                "records-cargo-files\",\n        \
                 \"//packages/alpha/files:alpha-files-cargo-files\",\n"
            )
            .replace("\"alpha/api\",\n", "\"alpha/api\",\n    \"alpha/files\",\n")
    );
}

#[test]
fn a_crate_named_unlike_its_directory_is_listed_by_its_own_name() {
    // Given a move that creates a crate whose directory is not its name
    let workspace = a_workspace_whose_root_reads(LISTS);

    // Then it is listed as a part is, since the first list is of names that are directories too
    assert_eq!(
        workspace.reading_after(
            &a_move_creating("packages/beta", "beta-text"),
            "BUILD.bazel"
        ),
        LISTS
            .replace(
                "rules-cargo-files\",\n",
                "rules-cargo-files\",\n        \"//packages/beta:beta-text-cargo-files\",\n"
            )
            .replace("\"omega/rules\",\n", "\"omega/rules\",\n    \"beta\",\n")
    );
}

#[test]
fn a_root_build_file_without_the_lists_is_left_as_it_is() {
    // Given a root build file that keeps no list of crates
    let root = "exports_files([\"Cargo.toml\"])\n";
    let workspace = a_workspace_whose_root_reads(root);

    // Then creating a crate changes nothing in it
    for to in ["packages/beta", "packages/alpha/files", "crates/beta"] {
        assert_eq!(
            workspace.reading_after(&a_move_creating(to, "beta"), "BUILD.bazel"),
            root
        );
    }
}

#[test]
fn an_interface_joins_only_the_list_the_guard_reads() {
    // Given a crate with no interface, in a workspace whose root build file keeps the lists
    let manifest = "[package]\nname = \"omega\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let build = "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \
                 \"omega\",\n)\n";
    let workspace = a_workspace_whose_root_reads(LISTS)
        .with("packages/omega/Cargo.toml", manifest)
        .with("packages/omega/BUILD.bazel", build)
        .with("packages/omega/src/lib.rs", "pub mod screen;\n")
        .with("packages/omega/src/screen.rs", "pub struct Screen;\n");
    let line = a_move_creating("packages/omega/api", "omega-api")
        .replace(
            "crates/origin/src/prompt.rs",
            "packages/omega/src/screen.rs",
        )
        .replace("prompt", "screen");

    // Then it is beside the crate's other parts there, and not among what cargo reads
    assert_eq!(
        workspace.reading_after(&line, "BUILD.bazel"),
        LISTS.replace(
            "\"omega/rules\",\n",
            "\"omega/rules\",\n    \"omega/api\",\n"
        )
    );
}
