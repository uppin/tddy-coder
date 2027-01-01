//! A caller that imports the moving module with a glob. The server reports its references at the
//! names in its code, where no path is written, and none at the `*`.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

const MOVING_PROMPT: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/destination","reexport":"none"}"#;

const CONSUMER: &str = "crates/consumer/src/lib.rs";
const CONSUMER_MANIFEST: &str = "crates/consumer/Cargo.toml";
const SCREEN: &str = "crates/origin/src/screen.rs";

/// The workspace, with a `consumer` that depends on `origin`, and the file `caller`, reading `text`,
/// which names `Prompt` of the moving module.
fn a_workspace_whose_prompt_is_named_in(caller: &str, text: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .with(
            CONSUMER_MANIFEST,
            "[package]\nname = \"consumer\"\n\n[dependencies]\norigin = { path = \"../origin\" }\n",
        )
        .with(
            "crates/consumer/BUILD.bazel",
            "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \
             \"consumer\",\n    deps = [\"//crates/origin\"],\n)\n",
        )
        .with(
            "crates/origin/src/lib.rs",
            "pub use origin_api::api;\n\npub mod home;\npub mod prompt;\npub mod screen;\n",
        )
        .with("crates/origin/src/home.rs", "pub struct Home;\n")
        .whose_moving_module_reads("pub struct Prompt;\n")
        .whose_item_is_named_in("Prompt", caller, text)
}

#[test]
fn a_glob_in_another_crate_follows_the_module() {
    // Given a crate that names an item through a glob of the module
    let workspace = a_workspace_whose_prompt_is_named_in(
        CONSUMER,
        "use origin::prompt::*;\n\npub fn ask(_: Prompt) {}\n",
    );

    // Then the glob names where the module is now, and the crate depends on it
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, CONSUMER),
        "use destination::prompt::*;\n\npub fn ask(_: Prompt) {}\n"
    );
    assert!(workspace
        .reading_after(MOVING_PROMPT, CONSUMER_MANIFEST)
        .ends_with("destination = { path = \"../destination\" }\n"));
}

#[test]
fn a_glob_in_the_crate_it_leaves_follows_the_module_however_it_is_written() {
    // Given the ways a module of the same crate, or one inside it, writes the glob
    for (written, after) in [
        (
            "use crate::prompt::*;\n\npub fn ask(_: Prompt) {}\n",
            "use destination::prompt::*;\n\npub fn ask(_: Prompt) {}\n",
        ),
        (
            "use super::prompt::*;\n\npub fn ask(_: Prompt) {}\n",
            "use destination::prompt::*;\n\npub fn ask(_: Prompt) {}\n",
        ),
        (
            "mod inner {\n    use super::super::prompt::*;\n    fn ask(_: Prompt) {}\n}\n",
            "mod inner {\n    use destination::prompt::*;\n    fn ask(_: Prompt) {}\n}\n",
        ),
    ] {
        let workspace = a_workspace_whose_prompt_is_named_in(SCREEN, written);

        // Then each names the destination
        assert_eq!(workspace.reading_after(MOVING_PROMPT, SCREEN), after);
    }
}

#[test]
fn a_glob_in_a_group_leaves_the_group() {
    // Given a group of the glob and two items that stay
    let workspace = a_workspace_whose_prompt_is_named_in(
        CONSUMER,
        "use origin::{home::Home, page::Page, prompt::*};\n\npub fn ask(_: Prompt) {}\n",
    );

    // Then only the glob is re-pointed
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, CONSUMER),
        "use origin::{home::Home, page::Page};\nuse destination::prompt::*;\n\n\
         pub fn ask(_: Prompt) {}\n"
    );
}

#[test]
fn two_names_from_one_glob_re_point_it_once() {
    // Given a caller that names the item twice
    let workspace = a_workspace_whose_prompt_is_named_in(
        CONSUMER,
        "use origin::prompt::*;\n\npub fn ask(_: Prompt) -> Prompt {\n    Prompt\n}\n",
    );

    // Then the glob is written once
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, CONSUMER),
        "use destination::prompt::*;\n\npub fn ask(_: Prompt) -> Prompt {\n    Prompt\n}\n"
    );
}

#[test]
fn a_glob_of_a_module_that_stays_is_left_alone() {
    // Given a caller with a glob of another module beside its import of the item
    let workspace = a_workspace_whose_prompt_is_named_in(
        CONSUMER,
        "use origin::home::*;\nuse origin::prompt::Prompt;\n\npub fn ask(_: Prompt, _: Home) {}\n",
    );

    // Then only the import follows the module
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, CONSUMER),
        "use origin::home::*;\nuse destination::prompt::Prompt;\n\n\
         pub fn ask(_: Prompt, _: Home) {}\n"
    );
}

#[test]
fn refuses_a_glob_written_as_a_member_of_the_module_s_own_group() {
    // Given a group that imports the module and everything in it
    let workspace = a_workspace_whose_prompt_is_named_in(
        CONSUMER,
        "use origin::prompt::{self, *};\n\npub fn ask(_: Prompt) {}\n",
    );

    // Then the refusal names the line to write apart
    let refusal = workspace
        .resolving(MOVING_PROMPT)
        .expect_err("the group is not one the move can rewrite");
    assert!(
        refusal.contains("crates/consumer/src/lib.rs:1")
            && refusal.contains("use origin::prompt::*;"),
        "{refusal}"
    );
}
