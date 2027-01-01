//! A crate that names the moved module only in its tests depends on the destination for its tests: in
//! `[dev-dependencies]` and `dev_deps`, not in `[dependencies]` and `deps`.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

const MOVING_PROMPT: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/destination","reexport":"none"}"#;
const MOVING_PROMPT_INTO_THE_INTERFACE: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/origin/api","reexport":"none"}"#;

const MANIFEST: &str = "crates/consumer/Cargo.toml";
const BUILD: &str = "crates/consumer/BUILD.bazel";
const LIBRARY: &str = "crates/consumer/src/lib.rs";
const A_TEST: &str = "crates/consumer/tests/asks.rs";

const ASKS: &str = "use origin::prompt::Prompt;\n\npub fn ask(_: Prompt) {}\n";

const DESTINATION_LINE: &str = "destination = { path = \"../destination\" }\n";

/// The workspace with a `consumer`, which depends on `origin` and, for its tests, on what `dev_line`
/// says.
fn a_workspace_with_a_consumer(dev_line: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .with(MANIFEST, &the_manifest_with(dev_line))
        .with(BUILD, &the_build_file_with(""))
        .with(LIBRARY, "")
        .whose_moving_module_reads("pub struct Prompt;\n")
}

fn the_manifest_with(dev_line: &str) -> String {
    format!(
        "[package]\nname = \"consumer\"\n\n[dependencies]\norigin = {{ path = \"../origin\" }}\n\n\
         [dev-dependencies]\n{dev_line}"
    )
}

/// The consumer's build file, with `more` after the labels its code depends on.
fn the_build_file_with(more: &str) -> String {
    format!(
        "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \
         \"consumer\",\n    deps = [\"//crates/origin\"],\n{more})\n"
    )
}

/// The attribute `dev_deps`, listing `label` alone.
fn dev_deps(label: &str) -> String {
    format!("    dev_deps = [\n        \"{label}\",\n    ],\n")
}

#[test]
fn a_crate_whose_integration_test_names_the_module_gains_a_dev_dependency() {
    // Given a crate that names the module in a file under `tests/` alone
    let workspace = a_workspace_with_a_consumer("").whose_item_is_named_in("Prompt", A_TEST, ASKS);

    // Then the destination is a dependency of its tests, in the manifest and in the build file
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, MANIFEST),
        the_manifest_with(DESTINATION_LINE)
    );
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, BUILD),
        the_build_file_with(&dev_deps("//crates/destination"))
    );
}

#[test]
fn a_crate_whose_unit_tests_name_the_module_gains_a_dev_dependency() {
    // Given the ways a library holds unit tests
    let in_a_file = "crates/consumer/src/asking/tests.rs";
    for (library, caller, text) in [
        (
            "",
            LIBRARY,
            "#[cfg(test)]\nmod tests {\n    use origin::prompt::Prompt;\n\n    fn ask(_: Prompt) \
             {}\n}\n",
        ),
        ("mod asking;\n", in_a_file, ASKS),
        (
            "mod asks;\n",
            "crates/consumer/src/asks.rs",
            "#![cfg(test)]\n\nuse origin::prompt::Prompt;\n\nfn ask(_: Prompt) {}\n",
        ),
    ] {
        let workspace = a_workspace_with_a_consumer("")
            .with(LIBRARY, library)
            .with(
                "crates/consumer/src/asking.rs",
                "#[cfg(test)]\nmod tests;\n",
            )
            .whose_item_is_named_in("Prompt", caller, text);

        // Then each is a dev-dependency
        assert_eq!(
            workspace.reading_after(MOVING_PROMPT, MANIFEST),
            the_manifest_with(DESTINATION_LINE),
            "{caller}"
        );
    }
}

#[test]
fn a_crate_that_names_the_module_in_its_code_too_gains_a_dependency_and_no_dev_dependency() {
    // Given a crate that names the module in a test and in its library
    let workspace = a_workspace_with_a_consumer("")
        .whose_item_is_named_in("Prompt", A_TEST, ASKS)
        .whose_item_is_named_in("Prompt", LIBRARY, ASKS);

    // Then it depends on the destination once
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, MANIFEST),
        the_manifest_with("").replace(
            "origin = { path = \"../origin\" }\n",
            &format!("origin = {{ path = \"../origin\" }}\n{DESTINATION_LINE}")
        )
    );
}

#[test]
fn a_crate_whose_tests_already_reach_the_destination_gains_nothing() {
    // Given a crate that has the destination as a dev-dependency and names the module in a test
    let workspace = a_workspace_with_a_consumer(DESTINATION_LINE)
        .whose_item_is_named_in("Prompt", A_TEST, ASKS);

    // Then its manifest stays as it is
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, MANIFEST),
        the_manifest_with(DESTINATION_LINE)
    );
}

#[test]
fn a_crate_whose_test_names_a_module_moved_into_an_interface_lists_it_for_its_tests() {
    // Given a module that moves into an interface, which a test of another crate names
    let workspace = a_workspace_with_a_consumer("")
        .with(
            "crates/origin/api/lib.rs",
            "#[path = \"mod.rs\"]\npub mod api;\n",
        )
        .with("crates/origin/api/mod.rs", "pub mod home;\n")
        .with("crates/origin/api/home.rs", "pub struct Home;\n")
        .whose_item_is_named_in("Prompt", A_TEST, ASKS);

    // Then that crate's build file lists the interface for its tests
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT_INTO_THE_INTERFACE, BUILD),
        the_build_file_with(&dev_deps("//crates/origin/api:api"))
    );
}
