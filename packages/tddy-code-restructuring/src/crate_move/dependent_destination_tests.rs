//! A module moves into a crate that depends on the one it leaves, so the destination is a caller of its
//! own new module: its library names it through `crate`, and no crate depends on itself.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

const INTO_THE_DEPENDENT: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/destination","reexport":"none"}"#;

const MANIFEST: &str = "crates/destination/Cargo.toml";
const BUILD_FILE: &str = "crates/destination/BUILD.bazel";

const MANIFEST_BEFORE: &str =
    "[package]\nname = \"destination\"\n\n[dependencies]\norigin = { path = \"../origin\" }\n";
const BUILD_FILE_BEFORE: &str = "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\n\
     tddy_rust_crate(\n    name = \"destination\",\n    deps = [\"//crates/origin\"],\n)\n";

/// The workspace, with a `destination` that depends on `origin` and whose file `caller`, reading
/// `text`, names `Prompt` of the moving module.
fn a_destination_naming_the_prompt_in(caller: &str, text: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .with(MANIFEST, MANIFEST_BEFORE)
        .with(BUILD_FILE, BUILD_FILE_BEFORE)
        .with("crates/destination/src/lib.rs", "pub mod host;\n")
        .whose_moving_module_reads("pub struct Prompt;\n")
        .whose_item_is_named_in("Prompt", caller, text)
}

/// The destination declares what it declared before the move: nothing it needs is new, itself least.
fn assert_declares_no_new_dependency(workspace: &AWorkspace) {
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, MANIFEST),
        MANIFEST_BEFORE
    );
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, BUILD_FILE),
        BUILD_FILE_BEFORE
    );
}

#[test]
fn an_import_in_the_destination_s_library_names_its_own_crate() {
    // Given a destination that imports an item of the module
    let caller = "crates/destination/src/host.rs";
    let workspace = a_destination_naming_the_prompt_in(caller, "pub use origin::prompt::Prompt;\n");

    // Then it reaches the module through `crate`, and does not depend on itself
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, caller),
        "pub use crate::prompt::Prompt;\n"
    );
    assert_declares_no_new_dependency(&workspace);
}

#[test]
fn a_path_in_a_body_of_the_destination_s_library_names_its_own_crate() {
    // Given a destination that writes the whole path where it uses the item
    let caller = "crates/destination/src/host.rs";
    let workspace =
        a_destination_naming_the_prompt_in(caller, "pub fn ask(_: origin::prompt::Prompt) {}\n");

    // Then the path starts at `crate`
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, caller),
        "pub fn ask(_: crate::prompt::Prompt) {}\n"
    );
    assert_declares_no_new_dependency(&workspace);
}

#[test]
fn a_group_in_the_destination_s_library_keeps_what_stays_and_names_its_own_crate_for_the_rest() {
    // Given a destination that imports the item beside two that stay in the origin
    let caller = "crates/destination/src/host.rs";
    let workspace = a_destination_naming_the_prompt_in(
        caller,
        "use origin::{clock::Clock, page::Page, prompt::Prompt};\n",
    );

    // Then only the moved item leaves the group
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, caller),
        "use origin::{clock::Clock, page::Page};\nuse crate::prompt::Prompt;\n"
    );
    assert_declares_no_new_dependency(&workspace);
}

#[test]
fn a_test_of_the_destination_names_it_from_outside() {
    // Given an integration test of the destination, which is a crate of its own
    let caller = "crates/destination/tests/asks.rs";
    let workspace = a_destination_naming_the_prompt_in(caller, "use origin::prompt::Prompt;\n");

    // Then it names the destination's library, which cargo and Bazel give it undeclared
    assert_eq!(
        workspace.reading_after(INTO_THE_DEPENDENT, caller),
        "use destination::prompt::Prompt;\n"
    );
    assert_declares_no_new_dependency(&workspace);
}

#[test]
fn a_binary_beside_the_destination_s_library_names_it_from_outside() {
    // Given the two places a binary's root sits beside a library
    for caller in [
        "crates/destination/src/main.rs",
        "crates/destination/src/bin/ask.rs",
    ] {
        let workspace = a_destination_naming_the_prompt_in(caller, "use origin::prompt::Prompt;\n");

        // Then it names the library, whose module its own crate does not have
        assert_eq!(
            workspace.reading_after(INTO_THE_DEPENDENT, caller),
            "use destination::prompt::Prompt;\n",
            "{caller}"
        );
        assert_declares_no_new_dependency(&workspace);
    }
}
