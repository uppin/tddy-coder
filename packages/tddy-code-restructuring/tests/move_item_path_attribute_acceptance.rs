//! `move_item` in a crate that declares a module with `#[path = "…"]`.
//!
//! The caller survey walks every module file of the crate. It resolved each `mod x;` from the
//! declaring module's directory alone (`x.rs` or `x/mod.rs`), so one `#[path]`-placed test module
//! anywhere in the crate refused **every** `move_item` in it as `plan is malformed: `mod tests;`
//! leads to neither …`. Seen in `tddy-agent-launch` (`#bounds` 6/13) and blocking the `#bounds`
//! sweep in `tddy-daemon-kernel` and `tddy-daemon-rpc`
//! (`docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr.md`).
//!
//! rustc resolves a `#[path]` on a `mod` declared at the top of a file relative to the directory
//! that file is in, so `#[path = "pairing_tests.rs"] mod tests;` in `src/pairing.rs` is
//! `src/pairing_tests.rs`. The survey must read it there, and the move must leave the declaration
//! and its file as they are.
//!
//! Load-sensitive: one server at a time, enforced by the harness within a process and by its
//! Bazel target, which runs its tests one at a time and declares the CPUs and memory they take.

mod harness;
mod same_crate;

use harness::{assert_compiles_with_its_tests, AFixtureWorkspace};
use same_crate::{
    a_move_item_into_a_new_module_op, an_app_holding, moving_items_into_a_new_module,
    the_anchor_over, what_a_static_check_finds_in,
};

const LIB: &str = "pub mod handler;\npub mod other;\npub mod pairing;\n";

const PAIRING: &str = concat!(
    "pub fn peer_has_no_such_session(code: u32) -> bool {\n",
    "    code == 404\n",
    "}\n",
    "\n",
    "pub fn split_pairing(code: u32) -> u32 {\n",
    "    code / 2\n",
    "}\n",
);

/// `pairing` with its unit tests placed beside it by `#[path]`, as `agent_tool_sockets.rs` does.
const PAIRING_WITH_PLACED_TESTS: &str = concat!(
    "pub fn peer_has_no_such_session(code: u32) -> bool {\n",
    "    code == 404\n",
    "}\n",
    "\n",
    "pub fn split_pairing(code: u32) -> u32 {\n",
    "    code / 2\n",
    "}\n",
    "\n",
    "#[cfg(test)]\n",
    "#[path = \"pairing_tests.rs\"]\n",
    "mod tests;\n",
);

const PAIRING_TESTS: &str = concat!(
    "use super::*;\n",
    "\n",
    "#[test]\n",
    "fn halves_a_pairing() {\n",
    "    assert_eq!(split_pairing(4), 2);\n",
    "}\n",
);

/// `other` with its unit tests placed beside it by `#[path]`: a module the move never touches.
const OTHER_WITH_PLACED_TESTS: &str = concat!(
    "pub fn host_name() -> &'static str {\n",
    "    \"host\"\n",
    "}\n",
    "\n",
    "#[cfg(test)]\n",
    "#[path = \"other_tests.rs\"]\n",
    "mod tests;\n",
);

const OTHER_TESTS: &str = concat!(
    "use super::*;\n",
    "\n",
    "#[test]\n",
    "fn names_the_host() {\n",
    "    assert_eq!(host_name(), \"host\");\n",
    "}\n",
);

const HANDLER: &str = concat!(
    "use crate::pairing::peer_has_no_such_session;\n",
    "\n",
    "pub fn handle(code: u32) -> bool {\n",
    "    peer_has_no_such_session(code)\n",
    "}\n",
);

/// A crate where a module the move does not touch places its tests with `#[path]`.
fn a_crate_with_a_placed_test_module_elsewhere() -> AFixtureWorkspace {
    an_app_holding(&[
        ("src/lib.rs", LIB),
        ("src/pairing.rs", PAIRING),
        ("src/other.rs", OTHER_WITH_PLACED_TESTS),
        ("src/other_tests.rs", OTHER_TESTS),
        ("src/handler.rs", HANDLER),
    ])
}

/// A crate where the file the item leaves places its own tests with `#[path]`.
fn a_crate_whose_origin_file_places_its_tests() -> AFixtureWorkspace {
    an_app_holding(&[
        ("src/lib.rs", "pub mod handler;\npub mod pairing;\n"),
        ("src/pairing.rs", PAIRING_WITH_PLACED_TESTS),
        ("src/pairing_tests.rs", PAIRING_TESTS),
        ("src/handler.rs", HANDLER),
    ])
}

#[tokio::test(flavor = "multi_thread")]
async fn a_static_check_does_not_refuse_a_placed_test_module_elsewhere_in_the_crate() {
    // Given a crate whose `other` module places its tests with `#[path]`
    let workspace = a_crate_with_a_placed_test_module_elsewhere();
    let anchor = the_anchor_over(&workspace, "src/pairing.rs", &["peer_has_no_such_session"]).await;

    // When a move of an item in `pairing` into a new module is checked without a server
    let findings = what_a_static_check_finds_in(
        &workspace,
        a_move_item_into_a_new_module_op(&anchor, "app", "answers", None),
    )
    .await;

    // Then the only finding is the deep-check note an item anchor always earns: the `#[path]`
    // declaration is not read as a missing module file, which would refuse before it
    assert_eq!(
        findings,
        vec![format!(
            "MoveItem in `src/pairing.rs` anchors by item, which only a deep check can resolve: \
             its module prefix matches the file, and whether the item is there, unambiguous and \
             unchanged needs `check --deep`"
        )],
        "the static check refused a crate holding a `#[path]` module:\n{}",
        findings.join("\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn moves_an_item_in_a_crate_that_places_a_test_module_elsewhere_with_a_path_attribute() {
    // Given a crate whose `other` module places its tests with `#[path]`
    let workspace = a_crate_with_a_placed_test_module_elsewhere();

    // When an item of `pairing` is moved into a new module `answers`
    moving_items_into_a_new_module(
        &workspace,
        "src/pairing.rs",
        &["peer_has_no_such_session"],
        "app",
        "answers",
        None,
    )
    .await
    .expect("the move applies in a crate holding a `#[path]` module");

    // Then the item moved, its caller follows, and the placed test module is untouched
    assert!(
        workspace
            .read("src/answers.rs")
            .contains("fn peer_has_no_such_session"),
        "the item did not arrive in the new module"
    );
    assert!(
        workspace
            .read("src/handler.rs")
            .contains("answers::peer_has_no_such_session"),
        "the caller still names the old module:\n{}",
        workspace.read("src/handler.rs")
    );
    assert_eq!(workspace.read("src/other.rs"), OTHER_WITH_PLACED_TESTS);
    assert_eq!(workspace.read("src/other_tests.rs"), OTHER_TESTS);
    assert_compiles_with_its_tests(&workspace);
}

#[tokio::test(flavor = "multi_thread")]
async fn moves_an_item_out_of_a_file_that_places_its_own_tests_with_a_path_attribute() {
    // Given `pairing` placing its own tests beside it with `#[path]`
    let workspace = a_crate_whose_origin_file_places_its_tests();

    // When one of its items is moved into a new module `answers`
    moving_items_into_a_new_module(
        &workspace,
        "src/pairing.rs",
        &["peer_has_no_such_session"],
        "app",
        "answers",
        None,
    )
    .await
    .expect("the move applies out of a file that places its tests with `#[path]`");

    // Then the item left, the `#[path]` declaration stayed with the file, and the tests still build
    let pairing = workspace.read("src/pairing.rs");
    assert!(
        !pairing.contains("fn peer_has_no_such_session"),
        "the item is still in its old file:\n{pairing}"
    );
    assert!(
        pairing.contains("#[path = \"pairing_tests.rs\"]\nmod tests;"),
        "the placed test module's declaration was lost or rewritten:\n{pairing}"
    );
    assert_eq!(workspace.read("src/pairing_tests.rs"), PAIRING_TESTS);
    assert!(
        !workspace.holds("src/pairing/pairing_tests.rs"),
        "the placed test file was relocated under the module's directory"
    );
    assert_compiles_with_its_tests(&workspace);
}
