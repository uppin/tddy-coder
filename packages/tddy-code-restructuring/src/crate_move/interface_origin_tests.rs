//! A module leaves the interface of a crate: an `api/` directory, whose modules sit beside its `mod.rs`
//! and whose dependencies only its build file declares.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};

const INTO_A_NEW_CRATE: &str = r#"{"op":"move_cluster_to_crate","anchor":{"kind":"symbol","file":"crates/origin/api/spawner.rs","path":"spawner"},"also":[{"kind":"symbol","file":"crates/origin/api/values.rs","path":"values"}],"to":"crates/origin/contract","name":"origin-contract","reexport":"none"}"#;
const THE_SPAWNER_ALONE: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/api/spawner.rs","path":"spawner"},"to":"crates/destination","reexport":"none"}"#;

const API_ROOT: &str = "crates/origin/api/mod.rs";
const API_BUILD: &str = "crates/origin/api/BUILD.bazel";
const ORIGIN_MANIFEST: &str = "crates/origin/Cargo.toml";
const SPAWNER: &str = "crates/origin/api/spawner.rs";
const VALUES: &str = "crates/origin/api/values.rs";

/// `origin`, whose interface holds a private `spawner` and `values` and re-exports their items, lists
/// `attributes`, and belongs to a crate that depends on `dependencies`.
fn an_interface_with(attributes: &str, dependencies: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .with(
            "crates/origin/src/lib.rs",
            "pub use origin_api::api;\n\npub mod screen;\n",
        )
        .with("crates/origin/src/screen.rs", "")
        .with(
            ORIGIN_MANIFEST,
            &format!(
                "[package]\nname = \"origin\"\nversion = \"0.3.0\"\nedition = \"2021\"\n\n\
                 [dependencies]\n{dependencies}"
            ),
        )
        .with(API_BUILD, &the_interface_rule(attributes))
        .with(
            "crates/origin/api/lib.rs",
            "#[path = \"mod.rs\"]\npub mod api;\n",
        )
        .with(
            API_ROOT,
            "mod spawner;\nmod values;\n\npub use spawner::{Spawner};\npub use values::{Size};\n",
        )
        .with(SPAWNER, "pub struct Spawner;\n")
        .with(VALUES, "pub struct Size;\n")
}

fn an_interface() -> AWorkspace {
    an_interface_with("", "")
}

fn the_interface_rule(attributes: &str) -> String {
    format!(
        "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    crate_name = \
         \"origin\",\n{attributes})\n"
    )
}

#[test]
fn its_modules_land_in_the_new_crate_and_its_root_re_exports_them_from_there() {
    // Given an interface whose two modules move together
    let workspace = an_interface();
    let after = |path: &str| workspace.reading_after(INTO_A_NEW_CRATE, path);

    // Then both are public modules of the new crate
    assert_eq!(
        after("crates/origin/contract/src/lib.rs"),
        "pub mod spawner;\npub mod values;\n"
    );
    assert_eq!(
        after("crates/origin/contract/src/values.rs"),
        "pub struct Size;\n"
    );

    // And the interface offers the same names, which it takes from that crate
    let root = after(API_ROOT);
    assert!(!root.contains("mod spawner;"), "{root}");
    assert!(
        root.contains("pub use origin_contract::spawner::{Spawner};\n")
            && root.contains("pub use origin_contract::values::{Size};\n"),
        "{root}"
    );
}

#[test]
fn a_facade_keeps_the_names_the_interface_offers() {
    // Given an interface that declares its modules for itself and re-exports their items
    let workspace = an_interface();
    let line = INTO_A_NEW_CRATE.replace("\"none\"", "\"glob\"");

    // When they move and leave a facade
    let root = workspace.reading_after(&line, API_ROOT);

    // Then its root takes the modules from the new crate, for itself, and offers what it did
    assert_eq!(
        root,
        "use origin_contract::{spawner, values};\n\npub use spawner::{Spawner};\npub use values::{Size};\n"
    );
    assert_eq!(
        workspace.reading_after(&line, API_BUILD),
        the_interface_rule(
            "    deps = [\n        \"//crates/origin/contract:origin-contract\",\n    ],\n"
        )
    );
}

#[test]
fn a_name_the_interface_re_exports_is_read_as_the_module_s_that_travels() {
    // Given a module that names an item of the other through the interface's root
    let workspace = an_interface().with(
        SPAWNER,
        "use super::Size;\nuse crate::api::values;\n\npub struct Spawner(pub Size, pub values::Size);\n",
    );

    // Then both paths name the module in the new crate, which has no `api`
    assert_eq!(
        workspace.reading_after(INTO_A_NEW_CRATE, "crates/origin/contract/src/spawner.rs"),
        "use crate::values::Size;\nuse crate::values;\n\npub struct Spawner(pub Size, pub values::Size);\n"
    );
}

#[test]
fn the_new_crate_declares_what_the_code_names_as_the_crate_around_the_interface_does() {
    // Given modules that name a registry crate and a crate of the workspace, each listed by the
    // interface's build file, beside one they do not name
    let workspace = an_interface_with(
        "    crates = [\n        \"bytes\",\n        \"tokio-1.49.0\",\n    ],\n    deps = \
         [\"//crates/destination\"],\n",
        "bytes = \"1\"\ntokio = { version = \"1\", features = [\"sync\"] }\n",
    )
    .with(
        SPAWNER,
        "use destination::Terminal;\nuse tokio::sync::oneshot;\n\npub struct Spawner(pub Terminal, pub oneshot::Sender<()>);\n",
    );
    let after = |path: &str| workspace.reading_after(INTO_A_NEW_CRATE, path);

    // Then its manifest has that crate's version, edition and line, and a path to the workspace's
    assert_eq!(
        after("crates/origin/contract/Cargo.toml"),
        "[package]\nname = \"origin-contract\"\nversion = \"0.3.0\"\nedition = \"2021\"\n\n\
         [dependencies]\ndestination = { path = \"../../destination\" }\n\
         tokio = { version = \"1\", features = [\"sync\"] }\n"
    );

    // And its build file calls the rule that crate calls, with the label
    assert_eq!(
        after("crates/origin/contract/BUILD.bazel"),
        "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \
         \"origin-contract\",\n    deps = [\n        \"//crates/destination\",\n    ],\n)\n"
    );
}

#[test]
fn another_interface_it_names_is_carried_by_its_label() {
    // Given a module that names an interface the one it leaves depends on
    let workspace = an_interface_with("    deps = [\"//crates/shared/api\"],\n", "").with(
        SPAWNER,
        "use shared_api::api::Clock;\n\npub struct Spawner(pub Clock);\n",
    );

    // Then the destination's build file lists it
    let build_file = workspace.reading_after(THE_SPAWNER_ALONE, "crates/destination/BUILD.bazel");
    assert!(
        build_file.contains("    deps = [\n        \"//crates/shared/api\",\n    ],\n"),
        "{build_file}"
    );
}

#[test]
fn the_interface_lists_the_crate_its_module_went_to_and_no_manifest_does() {
    // Given an interface that goes on re-exporting what leaves
    let workspace = an_interface();
    let before = workspace.workspace().read(ORIGIN_MANIFEST);

    // Then its build file has the crate, new or not
    assert_eq!(
        workspace.reading_after(INTO_A_NEW_CRATE, API_BUILD),
        the_interface_rule(
            "    deps = [\n        \"//crates/origin/contract:origin-contract\",\n    ],\n"
        )
    );
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, API_BUILD),
        the_interface_rule("    deps = [\n        \"//crates/destination\",\n    ],\n")
    );

    // And the crate around it, which names none of this, stays as it is
    assert_eq!(
        workspace.reading_after(INTO_A_NEW_CRATE, ORIGIN_MANIFEST),
        before.expect("it is there")
    );
}

#[test]
fn a_caller_in_the_implementation_names_the_destination_and_its_crate_depends_on_it() {
    // Given a public module of the interface, which the implementation reaches through `api`
    let caller = "crates/origin/src/screen.rs";
    let workspace = an_interface()
        .with(API_ROOT, "pub mod spawner;\n")
        .whose_item_of_is_named_in(
            SPAWNER,
            "Spawner",
            caller,
            "pub use crate::api::spawner::Spawner;\n",
        );

    // Then the caller names the destination, and the crate around the interface declares it
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, caller),
        "pub use destination::spawner::Spawner;\n"
    );
    let manifest = workspace.reading_after(THE_SPAWNER_ALONE, ORIGIN_MANIFEST);
    assert!(
        manifest.ends_with("[dependencies]\ndestination = { path = \"../destination\" }\n"),
        "{manifest}"
    );

    // And the interface, which no longer names the module, does not
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, API_BUILD),
        the_interface_rule("")
    );
}

#[test]
fn a_caller_in_an_interface_makes_the_interface_depend_on_the_destination_and_not_its_crate() {
    // Given a module that stays in the interface and names the one that leaves
    let caller = "crates/origin/api/home.rs";
    let workspace = an_interface()
        .with(API_ROOT, "pub mod home;\npub mod spawner;\n")
        .whose_item_of_is_named_in(
            SPAWNER,
            "Spawner",
            caller,
            "use super::spawner::Spawner;\n\npub struct Home(pub Spawner);\n",
        );
    let before = workspace.workspace().read(ORIGIN_MANIFEST);

    // Then it names the destination, which the interface's build file lists
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, caller),
        "use destination::spawner::Spawner;\n\npub struct Home(pub Spawner);\n"
    );
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, API_BUILD),
        the_interface_rule("    deps = [\n        \"//crates/destination\",\n    ],\n")
    );
    assert_eq!(
        workspace.reading_after(THE_SPAWNER_ALONE, ORIGIN_MANIFEST),
        before.expect("it is there")
    );
}

#[test]
fn a_module_below_another_leaves_the_file_that_declares_it() {
    // Given a module in a directory of the interface
    let workspace = an_interface()
        .with(API_ROOT, "pub mod outer;\n")
        .with("crates/origin/api/outer.rs", "pub mod inner;\n")
        .with("crates/origin/api/outer/inner.rs", "pub struct Inner;\n");
    let line = THE_SPAWNER_ALONE
        .replace("api/spawner.rs", "api/outer/inner.rs")
        .replace("\"path\":\"spawner\"", "\"path\":\"inner\"");

    // Then it lands at the destination's root
    assert_eq!(
        workspace.reading_after(&line, "crates/destination/src/inner.rs"),
        "pub struct Inner;\n"
    );
    assert_eq!(
        workspace.reading_after(&line, "crates/origin/api/outer.rs"),
        ""
    );
}

#[test]
fn a_module_moves_from_one_interface_into_another() {
    // Given a second interface, and a module of the first that names a crate both list
    let listing = "    crates = [\n        \"bytes\",\n    ],\n";
    let workspace = an_interface_with(listing, "bytes = \"1\"\n")
        .with(
            "crates/shared/api/lib.rs",
            "#[path = \"mod.rs\"]\npub mod api;\n",
        )
        .with("crates/shared/api/mod.rs", "")
        .with(SPAWNER, "pub struct Spawner(pub bytes::Bytes);\n");
    let line = THE_SPAWNER_ALONE.replace("crates/destination", "crates/shared/api");

    // Then the second declares the module and the crate, and the first lists the second
    assert_eq!(
        workspace.reading_after(&line, "crates/shared/api/mod.rs"),
        "pub mod spawner;\n"
    );
    let build_file = workspace.reading_after(&line, "crates/shared/api/BUILD.bazel");
    assert!(build_file.contains("\"bytes\""), "{build_file}");
    assert_eq!(
        workspace.reading_after(&line, API_BUILD),
        the_interface_rule(&format!(
            "{listing}    deps = [\n        \"//crates/shared/api:api\",\n    ],\n"
        ))
    );
}

#[test]
fn refuses_a_module_that_names_one_staying_in_the_interface() {
    // Given a module that names an item of one the plan leaves behind
    let workspace = an_interface().with(
        SPAWNER,
        "use super::Size;\n\npub struct Spawner(pub Size);\n",
    );

    // When it moves alone
    let refusal = workspace
        .resolving(THE_SPAWNER_ALONE)
        .expect_err("the interface and the destination would depend on each other");

    // Then the path that makes the cycle is named where it is defined
    assert!(
        refusal.contains("`origin_api`") && refusal.contains("origin_api::api::values::Size"),
        "{refusal}"
    );
}

#[test]
fn tests_of_what_moves_may_go_on_naming_the_interface() {
    // Given a module whose tests alone name an item of one that stays
    let workspace = an_interface().with(
        SPAWNER,
        "pub struct Spawner;\n\n#[cfg(test)]\nmod tests {\n    use crate::api::Size;\n}\n",
    );

    // Then they name the interface's crate, whose label the destination has for its tests
    let moved = workspace.reading_after(THE_SPAWNER_ALONE, "crates/destination/src/spawner.rs");
    assert!(
        moved.contains("    use origin_api::api::values::Size;\n"),
        "{moved}"
    );
    let build_file = workspace.reading_after(THE_SPAWNER_ALONE, "crates/destination/BUILD.bazel");
    assert!(
        build_file.contains("    dev_deps = [\n        \"//crates/origin/api:api\",\n    ],\n"),
        "{build_file}"
    );
}

#[test]
fn refuses_a_crate_whose_line_the_crate_around_the_interface_does_not_have() {
    // Given an interface that lists a registry crate its package's manifest does not declare
    let workspace = an_interface_with("    crates = [\"bytes\"],\n", "")
        .with(SPAWNER, "pub struct Spawner(pub bytes::Bytes);\n");

    // When the module that names it moves
    let refusal = workspace
        .resolving(THE_SPAWNER_ALONE)
        .expect_err("nothing says which version it is");

    // Then the crate and both files are named
    for named in ["`bytes`", API_BUILD, ORIGIN_MANIFEST] {
        assert!(refusal.contains(named), "{refusal}");
    }
}

#[test]
fn refuses_to_leave_the_destination_to_the_interface_s_tests_alone() {
    // Given a module that stays, whose tests alone name the one that leaves
    let workspace = an_interface()
        .with(API_ROOT, "pub mod home;\npub mod spawner;\n")
        .whose_item_of_is_named_in(
            SPAWNER,
            "Spawner",
            "crates/origin/api/home.rs",
            "pub struct Home;\n\n#[cfg(test)]\nmod tests {\n    use crate::api::spawner::Spawner;\n}\n",
        );

    // Then the label with nowhere to go is named
    let refusal = workspace
        .resolving(THE_SPAWNER_ALONE)
        .expect_err("an interface's rule takes no workspace crate for tests");
    assert!(
        refusal.contains("`//crates/destination`") && refusal.contains(API_BUILD),
        "{refusal}"
    );
}
