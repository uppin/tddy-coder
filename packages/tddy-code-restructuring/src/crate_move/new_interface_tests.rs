//! A move whose line carries `name` and whose `to` is an `api/` that does not exist creates the
//! interface: its build file and root, and what makes the crate it belongs to have one.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};
use crate::edit::FileEdit;

const INTO_A_NEW_INTERFACE: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/destination/src/prompt.rs","path":"prompt"},"to":"crates/destination/api","name":"destination-api","reexport":"none"}"#;

const ROOT: &str = "crates/destination/src/lib.rs";

/// The workspace, with a crate `destination` that has no interface and declares a module `prompt`.
fn a_workspace_whose_crate_has_no_interface() -> AWorkspace {
    a_workspace_with_interfaces()
        .with(
            ROOT,
            "//! What the crate is.\n\npub mod prompt;\npub mod screen;\n",
        )
        .with("crates/destination/src/prompt.rs", "pub struct Prompt;\n")
        .with("crates/destination/src/screen.rs", "pub struct Screen;\n")
}

#[test]
fn creates_the_interface_the_module_moves_into() {
    // Given a crate with no interface
    let workspace = a_workspace_whose_crate_has_no_interface();

    // Then its `api/` has the three files every interface has, and the module
    let reading = |path: &str| workspace.reading_after(INTO_A_NEW_INTERFACE, path);
    assert_eq!(
        reading("crates/destination/api/BUILD.bazel"),
        "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    crate_name = \
         \"destination\",\n)\n"
    );
    assert!(
        reading("crates/destination/api/lib.rs").ends_with("#[path = \"mod.rs\"]\npub mod api;\n")
    );
    assert!(reading("crates/destination/api/mod.rs").ends_with("pub mod prompt;\n"));
    assert_eq!(
        reading("crates/destination/api/prompt.rs"),
        "pub struct Prompt;\n"
    );
}

#[test]
fn gives_the_crate_its_interface() {
    // Given a crate with no interface
    let workspace = a_workspace_whose_crate_has_no_interface();

    // Then its rule says it has one, and its root re-exports it
    let reading = |path: &str| workspace.reading_after(INTO_A_NEW_INTERFACE, path);
    assert_eq!(
        reading("crates/destination/BUILD.bazel"),
        "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \
         \"destination\",\n    has_api = True,\n)\n"
    );
    assert_eq!(
        reading(ROOT),
        "//! What the crate is.\n\npub use destination_api::api;\n\npub mod screen;\n"
    );
}

#[test]
fn re_points_what_the_crate_s_root_re_exports_of_the_module() {
    // Given a root that re-exports an item of the module, below where it gains the interface
    let workspace = a_workspace_whose_crate_has_no_interface().whose_item_of_is_named_in(
        "crates/destination/src/prompt.rs",
        "Prompt",
        ROOT,
        "//! What the crate is.\n\npub mod prompt;\npub mod screen;\n\npub use prompt::Prompt;\n",
    );

    // Then the root gains the interface and names the item in it
    assert_eq!(
        workspace.reading_after(INTO_A_NEW_INTERFACE, ROOT),
        "//! What the crate is.\n\npub use destination_api::api;\n\npub mod screen;\n\npub use \
         destination_api::api::prompt::Prompt;\n"
    );
}

#[test]
fn creates_no_cargo_crate() {
    // Given a crate with no interface
    let workspace = a_workspace_whose_crate_has_no_interface();

    // When the move is resolved
    let edit = workspace
        .resolving(INTO_A_NEW_INTERFACE)
        .expect("the move resolves");

    // Then no manifest is created or changed, and no file is changed twice
    let mut changed: Vec<&str> = Vec::new();
    for change in &edit.changes {
        match change {
            FileEdit::Create { path } => assert!(!path.ends_with("Cargo.toml"), "{path}"),
            FileEdit::Change { path, .. } => {
                assert!(!path.ends_with("Cargo.toml"), "{path}");
                assert!(!changed.contains(&path.as_str()), "{path} is changed twice");
                changed.push(path);
            }
            FileEdit::Rename { .. } => {}
        }
    }
}

#[test]
fn a_later_line_moves_into_the_interface_an_earlier_one_created() {
    // Given a plan that creates the interface and then moves another module into it
    let workspace = a_workspace_whose_crate_has_no_interface();
    let second = INTO_A_NEW_INTERFACE
        .replace("prompt", "screen")
        .replace(",\"name\":\"destination-api\"", "");

    // Then `check` finds nothing against the second
    let findings = workspace.unrunnable(&format!("{INTO_A_NEW_INTERFACE}\n{second}"));
    assert_eq!(findings, "");
}

#[test]
fn refuses_a_name_that_is_not_the_crate_s_interface() {
    // Given a line that names the interface something else
    let workspace = a_workspace_whose_crate_has_no_interface();
    let line = INTO_A_NEW_INTERFACE.replace("destination-api", "prompts");

    // Then the name it has to have is given
    let refusal = workspace
        .resolving(&line)
        .expect_err("an interface is named after its crate");
    assert!(refusal.contains("`destination-api`"), "{refusal}");
}

#[test]
fn refuses_to_create_an_interface_that_is_there() {
    // Given a crate that has an interface
    let workspace = a_workspace_with_interfaces().whose_moving_module_reads("pub struct Prompt;\n");
    let line = INTO_A_NEW_INTERFACE.replace("destination", "origin");

    // Then the line is told to drop `name`
    let refusal = workspace
        .resolving(&line)
        .expect_err("it would be created twice");
    assert!(
        refusal.contains("already an interface — drop `name`"),
        "{refusal}"
    );
}

#[test]
fn refuses_a_crate_whose_root_has_an_api_of_its_own() {
    // Given a crate with a module called `api`
    let workspace = a_workspace_whose_crate_has_no_interface()
        .with(ROOT, "pub mod api;\npub mod prompt;\n")
        .with("crates/destination/src/api.rs", "");

    // Then the re-export would bind the name twice
    let refusal = workspace
        .resolving(INTO_A_NEW_INTERFACE)
        .expect_err("the name is taken");
    assert!(
        refusal.contains("`api`") && refusal.contains(ROOT),
        "{refusal}"
    );
}
