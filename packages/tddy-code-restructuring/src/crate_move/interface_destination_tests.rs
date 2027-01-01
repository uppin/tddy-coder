//! A module moves into the interface of the crate it leaves: an `api/` directory, which Bazel alone
//! knows, with its modules beside its `mod.rs` and no manifest of its own.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

const INTO_THE_INTERFACE: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/origin/api","reexport":"none"}"#;

const API_BUILD: &str = "crates/origin/api/BUILD.bazel";
const MOVED: &str = "crates/origin/api/prompt.rs";

/// The workspace, with an interface of `origin` that holds the module `home`.
fn a_workspace_whose_origin_has_an_interface() -> AWorkspace {
    a_workspace_with_interfaces()
        .with(
            "crates/origin/api/lib.rs",
            "#[path = \"mod.rs\"]\npub mod api;\n",
        )
        .with("crates/origin/api/mod.rs", "pub mod home;\n")
        .with("crates/origin/api/home.rs", "pub struct Home;\n")
}

/// `origin`'s interface listing `entries` in `attribute`.
fn the_interface_listing(attribute: &str, entries: &str) -> String {
    format!(
        "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    crate_name = \
         \"origin\",\n    {attribute} = [\n        \"{entries}\",\n    ],\n)\n"
    )
}

#[test]
fn a_module_lands_beside_the_interface_s_others() {
    // Given a module that needs nothing
    let workspace = a_workspace_whose_origin_has_an_interface()
        .whose_moving_module_reads("pub struct Prompt;\n");

    // Then its file is in the interface's directory, whose `mod.rs` declares it
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, MOVED),
        "pub struct Prompt;\n"
    );
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, "crates/origin/api/mod.rs"),
        "pub mod home;\npub mod prompt;\n"
    );
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, "crates/origin/src/lib.rs"),
        "pub use origin_api::api;\n\n"
    );
}

#[test]
fn a_path_into_the_interface_stays_as_it_is() {
    // Given a module that names another module of the interface
    let text = "use crate::api::home::Home;\n\npub struct Prompt(pub Home);\n";
    let workspace = a_workspace_whose_origin_has_an_interface().whose_moving_module_reads(text);

    // Then `crate::api` means the same there
    assert_eq!(workspace.reading_after(INTO_THE_INTERFACE, MOVED), text);
}

#[test]
fn no_manifest_changes() {
    // Given a module that names another interface
    let workspace = a_workspace_whose_origin_has_an_interface()
        .whose_moving_module_reads("use shared_api::api::Clock;\n\npub fn of(_: Clock) {}\n");
    let manifests = ["Cargo.toml", "crates/origin/Cargo.toml"];
    let before = manifests.map(|path| workspace.workspace().read(path).expect("it is there"));

    // Then the label goes to the interface's build file, and no manifest hears of the move
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, API_BUILD),
        the_interface_listing("deps", "//crates/shared/api:api")
    );
    assert_eq!(
        manifests.map(|path| workspace.reading_after(INTO_THE_INTERFACE, path)),
        before
    );
}

#[test]
fn a_registry_crate_is_listed_as_another_interface_lists_it() {
    // Given a module that uses a macro crate, which the interface of `shared` lists as one
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "Cargo.toml",
            "[workspace]\nmembers = [\n    \"crates/origin\",\n    \"crates/shared\",\n]\n",
        )
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\n\n[dependencies]\nasync-trait = \"0.1\"\n",
        )
        .with(
            "crates/shared/api/BUILD.bazel",
            "tddy_rust_api(\n    crate_name = \"shared\",\n    proc_macro_crates = \
             [\"async-trait\"],\n)\n",
        )
        .whose_moving_module_reads(
            "use async_trait::async_trait;\n\n#[async_trait]\npub trait Prompts {}\n",
        );

    // Then the origin's interface lists it the same way
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, API_BUILD),
        the_interface_listing("proc_macro_crates", "async-trait")
    );
}

#[test]
fn refuses_a_registry_crate_no_interface_lists() {
    // Given a module that uses a crate no interface has
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\n\n[dependencies]\nserde = \"1\"\n",
        )
        .whose_moving_module_reads("use serde::Serialize;\n\npub fn of(_: impl Serialize) {}\n");

    // When the move is resolved
    let refusal = workspace
        .resolving(INTO_THE_INTERFACE)
        .expect_err("nothing says which attribute takes it");

    // Then the crate and the two places it could go are named
    for named in ["`serde`", "`crates`", "`proc_macro_crates`", API_BUILD] {
        assert!(refusal.contains(named), "{refusal}");
    }
}

#[test]
fn refuses_a_module_that_needs_the_implementation() {
    // Given a module that calls one that stays in the implementation
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "crates/origin/src/lib.rs",
            "pub use origin_api::api;\n\npub mod prompt;\npub mod store;\n",
        )
        .with("crates/origin/src/store.rs", "pub struct Store;\n")
        .whose_moving_module_reads("use crate::store::Store;\n\npub fn of(_: Store) {}\n");

    // Then the path that would make the interface depend on its implementation is named
    let refusal = workspace
        .resolving(INTO_THE_INTERFACE)
        .expect_err("the implementation depends on its interface");
    assert!(refusal.contains("origin::store::Store"), "{refusal}");
}

#[test]
fn refuses_a_directory_that_is_neither_a_crate_nor_an_interface() {
    // Given a directory whose build file declares no interface
    let workspace = a_workspace_with_interfaces()
        .with(
            "crates/origin/api/BUILD.bazel",
            "filegroup(name = \"api\")\n",
        )
        .whose_moving_module_reads("pub struct Prompt;\n");

    // Then it is no destination
    let refusal = workspace
        .resolving(INTO_THE_INTERFACE)
        .expect_err("there is nothing to move into");
    assert!(
        refusal.contains("`crates/origin/api` is not a crate"),
        "{refusal}"
    );
}

#[test]
fn a_crate_listed_in_two_versions_is_listed_in_the_one_the_origin_asks_for() {
    // Given two interfaces that list two versions of a crate, and an origin that asks for the second
    let listing = |package: &str, version: &str| {
        format!(
            "tddy_rust_api(\n    crate_name = \"{package}\",\n    crates = \
             [\"thiserror-{version}\"],\n)\n"
        )
    };
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "Cargo.toml",
            "[workspace]\nmembers = [\n    \"crates/origin\",\n    \"crates/shared\",\n    \
             \"crates/clock\",\n]\n",
        )
        .with(
            "crates/shared/api/BUILD.bazel",
            &listing("shared", "1.0.69"),
        )
        .with("crates/clock/api/BUILD.bazel", &listing("clock", "2.0.18"))
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\n\n[dependencies]\nthiserror = \"2\"\n",
        )
        .whose_moving_module_reads("use thiserror::Error;\n\npub fn of(_: impl Error) {}\n");

    // Then the interface gets that version
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, API_BUILD),
        the_interface_listing("crates", "thiserror-2.0.18")
    );
}

#[test]
fn a_caller_in_another_crate_names_the_interface_and_lists_it() {
    // Given a crate that names an item of the module
    let caller = "crates/destination/src/lib.rs";
    let workspace = a_workspace_whose_origin_has_an_interface()
        .whose_moving_module_reads("pub struct Prompt;\n")
        .whose_item_is_named_in("Prompt", caller, "pub use origin::prompt::Prompt;\n");

    // Then it names the interface, whose label its build file gains, and no manifest line
    let manifest = "crates/destination/Cargo.toml";
    let before = workspace.workspace().read(manifest).expect("it is there");
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, caller),
        "pub use origin_api::api::prompt::Prompt;\n"
    );
    let build_file = workspace.reading_after(INTO_THE_INTERFACE, "crates/destination/BUILD.bazel");
    assert!(
        build_file.contains("    deps = [\n        \"//crates/origin/api:api\",\n    ],\n"),
        "{build_file}"
    );
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, manifest),
        before
    );
}

#[test]
fn a_caller_in_the_implementation_needs_no_new_label() {
    // Given a module of the same crate that names an item of the moving one
    let caller = "crates/origin/src/screen.rs";
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "crates/origin/src/lib.rs",
            "pub use origin_api::api;\n\npub mod prompt;\npub mod screen;\n",
        )
        .whose_moving_module_reads("pub struct Prompt;\n")
        .whose_item_is_named_in("Prompt", caller, "pub use crate::prompt::Prompt;\n");

    // Then it names the interface, which `has_api` already gives its crate
    let build_file = "crates/origin/BUILD.bazel";
    let before = workspace.workspace().read(build_file).expect("it is there");
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, caller),
        "pub use origin_api::api::prompt::Prompt;\n"
    );
    assert_eq!(
        workspace.reading_after(INTO_THE_INTERFACE, build_file),
        before
    );
}

#[test]
fn a_facade_re_exports_from_the_interface() {
    // Given a move that leaves the old path in place
    let line = INTO_THE_INTERFACE.replace("\"none\"", "\"glob\"");
    let workspace = a_workspace_whose_origin_has_an_interface()
        .whose_moving_module_reads("pub struct Prompt;\n");

    // Then the crate re-exports the module from where it is now
    let root = workspace.reading_after(&line, "crates/origin/src/lib.rs");
    assert!(
        root.contains("pub use origin_api::api::prompt;\n"),
        "{root}"
    );
}

#[test]
fn refuses_a_module_the_interface_already_has() {
    // Given an interface with a module of that name
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with("crates/origin/api/mod.rs", "pub mod prompt;\n")
        .with("crates/origin/api/prompt.rs", "pub struct Prompt;\n")
        .whose_moving_module_reads("pub struct Prompt;\n");

    // Then moving there would merge the two, which `check` says without a language server
    let findings = workspace.unrunnable(INTO_THE_INTERFACE);
    assert!(
        findings.contains("declares `prompt` in crates/origin/api/mod.rs"),
        "{findings}"
    );
}

#[test]
fn refuses_a_workspace_crate_only_the_module_s_tests_name() {
    // Given a module whose tests use a crate of the workspace
    let workspace = a_workspace_whose_origin_has_an_interface()
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\n\n[dev-dependencies]\ndestination = { path = \
             \"../destination\" }\n",
        )
        .whose_moving_module_reads(
            "pub struct Prompt;\n\n#[cfg(test)]\nmod tests {\n    use destination::Fixture;\n}\n",
        );

    // Then the label with nowhere to go is named
    let refusal = workspace
        .resolving(INTO_THE_INTERFACE)
        .expect_err("an interface's rule takes no such label");
    assert!(refusal.contains("`//crates/destination`"), "{refusal}");
}
