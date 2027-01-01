//! `repoint_facade_imports` over the two shapes it passed by: a path that goes through a `pub use`
//! of **another** crate (`mid::config::Settings`, where `mid` holds `pub use kernel::config;`), and a
//! file outside the package's library, such as an integration test.
//!
//! No rust-analyzer: the operation reads text alone. The workspace is the one of `facade_imports`.

mod facade_imports;
mod harness;

use facade_imports::{
    a_repoint_of_the_file, an_app_declaring, deep_checking, refusal_of, the_file_after,
    the_notes_of, ALL_DEPENDENCIES, A_RS,
};
use harness::AFixtureWorkspace;

const THE_TEST: &str = "app/tests/settings.rs";

/// `app` with `a.rs` holding `a`, where the root of `mid`, a crate it depends on, holds `mid`.
fn an_app_over_a_mid_holding(mid: &str, a: &str) -> AFixtureWorkspace {
    an_app_declaring(ALL_DEPENDENCIES, "", a, &[("../mid/src/lib.rs", mid)])
}

/// `app` with an integration test holding `text`, over `dependencies` and `dev_dependencies`.
fn an_app_tested_by(dependencies: &str, dev_dependencies: &str, text: &str) -> AFixtureWorkspace {
    an_app_declaring(
        dependencies,
        dev_dependencies,
        "",
        &[("tests/settings.rs", text)],
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_through_another_crates_facade_is_re_pointed_in_a_use_a_group_and_a_body() {
    // Given a crate that names three items through `mid`, which passes on `kernel::config`
    let workspace = an_app_over_a_mid_holding(
        "pub use kernel::config;\npub struct Own;\n",
        concat!(
            "use mid::config::Settings;\n",
            "use mid::{config::Limits, Own};\n",
            "\n",
            "pub fn limit() -> u32 {\n",
            "    mid::config::standard_limits().max\n",
            "}\n",
        ),
    );

    // When it is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then each names `kernel`, and what `mid` defines stays
    assert_eq!(
        after,
        concat!(
            "use kernel::config::Settings;\n",
            "use mid::{Own};\n",
            "use kernel::config::Limits;\n",
            "\n",
            "pub fn limit() -> u32 {\n",
            "    kernel::config::standard_limits().max\n",
            "}\n",
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_is_re_pointed_to_the_name_the_facade_uses_not_into_a_private_module() {
    // Given a `kernel` that keeps the item's module private and passes the item on at its root
    let workspace = an_app_declaring(
        ALL_DEPENDENCIES,
        "",
        "use mid::Token;\nuse crate::Key;\n",
        &[
            (
                "../kernel/src/lib.rs",
                "mod hidden;\npub use hidden::{Key, Token};\n",
            ),
            (
                "../kernel/src/hidden.rs",
                "pub struct Key;\npub struct Token;\n",
            ),
            ("../mid/src/lib.rs", "pub use kernel::Token;\n"),
            ("src/lib.rs", "pub use kernel::Key;\n\nmod a;\n"),
        ],
    );

    // When it is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then both paths are ones another crate can write
    assert_eq!(after, "use kernel::Token;\nuse kernel::Key;\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_through_another_crates_facade_that_cannot_be_re_pointed_stays_and_a_note_says_why()
{
    // Given a package that depends on `mid` and not on `kernel`, whose item `mid` passes on
    let before = "use mid::config::Settings;\n";
    let workspace = an_app_declaring(
        "agents = { path = \"../agents\" }\nmid = { path = \"../mid\" }\nregcrate = \"1\"\n",
        "",
        before,
        &[],
    );
    let plan = workspace.a_plan_of(&[a_repoint_of_the_file(A_RS)]);

    // When the plan is deep-checked, and applied
    let (findings, account) = deep_checking(&workspace, plan).await;
    let after = the_file_after(&workspace, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then the path, which still resolves, stays, and the note names it and the crate
    assert_eq!(findings.expect("the check runs"), Vec::<String>::new());
    assert_eq!(after, before);
    let notes = the_notes_of(&account).join("\n");
    assert!(
        notes.contains("app/src/a.rs:1")
            && notes.contains("mid::config::Settings")
            && notes.contains("`kernel`"),
        "{notes}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_paths_on_one_line_are_each_re_pointed() {
    // Given a signature that names two items, one twice and one whose name begins with the other's
    let workspace = an_app_declaring(
        ALL_DEPENDENCIES,
        "",
        "pub fn f(_: crate::config::SettingsFile, _: crate::config::Settings) -> crate::config::Settings {}\n",
        &[(
            "../kernel/src/config.rs",
            "pub struct Settings;\npub struct SettingsFile;\n",
        )],
    );

    // When it is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then every one of the three is
    assert_eq!(
        after,
        "pub fn f(_: kernel::config::SettingsFile, _: kernel::config::Settings) -> kernel::config::Settings {}\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_integration_test_is_re_pointed_and_its_own_modules_are_left_alone() {
    // Given a test that reaches `kernel` through the package and through `mid`, beside a module of its own
    let workspace = an_app_tested_by(
        ALL_DEPENDENCIES,
        "",
        concat!(
            "mod config {\n    pub struct Settings;\n}\n",
            "use app::config::Limits;\n",
            "use crate::config::Settings;\n",
            "\n",
            "#[test]\nfn limits() {\n",
            "    let _: Limits = app::config::standard_limits();\n",
            "    let _ = mid::config::standard_limits();\n",
            "}\n",
        ),
    );

    // When it is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(THE_TEST), THE_TEST).await;

    // Then the library's facades are followed, and `crate::` stays the test's own
    assert_eq!(
        after,
        concat!(
            "mod config {\n    pub struct Settings;\n}\n",
            "use kernel::config::Limits;\n",
            "use crate::config::Settings;\n",
            "\n",
            "#[test]\nfn limits() {\n",
            "    let _: Limits = kernel::config::standard_limits();\n",
            "    let _ = kernel::config::standard_limits();\n",
            "}\n",
        )
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_integration_test_may_name_a_dev_dependency() {
    // Given a package that has `kernel` for its tests alone
    let workspace = an_app_tested_by(
        "agents = { path = \"../agents\" }\nmid = { path = \"../mid\" }\nregcrate = \"1\"\n",
        "kernel = { path = \"../kernel\" }\n",
        "use mid::config::Limits;\n",
    );

    // When its test is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(THE_TEST), THE_TEST).await;

    // Then it names `kernel`
    assert_eq!(after, "use kernel::config::Limits;\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_to_an_interface_is_re_pointed_where_the_build_file_lists_it() {
    // Given `kernel`'s interface, which has no manifest, passed on by `mid` and by the package itself
    let interface = "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    crate_name = \"kernel\",\n)\n";
    let listing = "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \"app\",\n    deps = [\n        \"//kernel/api\",\n        \"//mid\",\n    ],\n)\n";
    let over = |build: &str| {
        an_app_declaring(
            ALL_DEPENDENCIES,
            "",
            "use crate::routing::Route;\nuse mid::routing::Table;\n",
            &[
                ("../MODULE.bazel", "module(name = \"w\")\n"),
                ("../kernel/api/BUILD.bazel", interface),
                ("../kernel/api/mod.rs", "pub mod routing;\n"),
                ("../mid/src/lib.rs", "pub use kernel_api::api::routing;\n"),
                (
                    "src/lib.rs",
                    "pub use kernel_api::api::routing;\n\nmod a;\n",
                ),
                ("BUILD.bazel", build),
            ],
        )
    };

    // When the package lists the interface, and when it does not
    let listed = over(listing);
    let after = the_file_after(&listed, a_repoint_of_the_file(A_RS), A_RS).await;
    let refusal = refusal_of(
        &over(&listing.replace("        \"//kernel/api\",\n", "")),
        a_repoint_of_the_file(A_RS),
    )
    .await;

    // Then the listed one is named, and the other is refused naming both files that could declare it
    assert_eq!(
        after,
        "use kernel_api::api::routing::Route;\nuse kernel_api::api::routing::Table;\n"
    );
    assert!(
        refusal.contains("kernel_api") && refusal.contains("BUILD.bazel"),
        "{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_item_is_looked_for_in_every_module_a_facade_passes_on() {
    // Given a `mid` that passes on all of two modules of `kernel`, the item being in the second
    let workspace = an_app_over_a_mid_holding(
        "pub use kernel::{config, paths};\npub use config::*;\npub use paths::*;\n",
        "use mid::home;\nuse mid::Settings;\n",
    );

    // When it is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then each item is named where it is
    assert_eq!(
        after,
        "use kernel::paths::home;\nuse kernel::config::Settings;\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_crate_the_build_file_does_not_list_is_not_named() {
    // Given a package whose manifest declares `kernel`, and whose build file lists `mid` and, or not, `kernel`
    let before = "use mid::config::Settings;\n";
    let over = |labels: &str| {
        let build = format!(
            "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \"app\",\n    deps = [{labels}],\n)\n"
        );
        an_app_declaring(
            ALL_DEPENDENCIES,
            "",
            before,
            &[
                ("../MODULE.bazel", "module(name = \"w\")\n"),
                ("BUILD.bazel", &build),
            ],
        )
    };
    let unlisted = over("\"//mid\"");
    let plan = unlisted.a_plan_of(&[a_repoint_of_the_file(A_RS)]);

    // When each is re-pointed
    let (_, account) = deep_checking(&unlisted, plan).await;
    let stays = the_file_after(&unlisted, a_repoint_of_the_file(A_RS), A_RS).await;
    let listed = over("\"//mid\", \"//kernel:kernel\"");
    let moves = the_file_after(&listed, a_repoint_of_the_file(A_RS), A_RS).await;

    // Then the path follows only where Bazel can build it, and the note names the file to change
    assert_eq!(stays, before);
    assert_eq!(moves, "use kernel::config::Settings;\n");
    let notes = the_notes_of(&account).join("\n");
    assert!(
        notes.contains("`kernel`") && notes.contains("`BUILD.bazel` does not list"),
        "{notes}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_another_package_compiles_names_only_crates_both_have() {
    // Given a support file of `app`'s tests that the tests-only package `app/whole` compiles too, which
    // has `kernel` or not
    let support = "app/tests/support/mod.rs";
    let before = "use mid::config::Settings;\n";
    let over = |dependencies: &str| {
        let manifest = format!(
            "[package]\nname = \"app-whole\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dev-dependencies]\n{dependencies}"
        );
        an_app_declaring(
            ALL_DEPENDENCIES,
            "",
            "",
            &[
                (
                    "../Cargo.toml",
                    "[workspace]\nresolver = \"2\"\nmembers = [\"app\", \"app/whole\", \"kernel\", \"agents\", \"mid\"]\n",
                ),
                ("tests/support/mod.rs", before),
                ("whole/Cargo.toml", &manifest),
                (
                    "whole/tests/all.rs",
                    "#[path = \"../../tests/support/mod.rs\"]\nmod support;\n",
                ),
            ],
        )
    };
    let without = over("mid = { path = \"../../mid\" }\n");
    let plan = without.a_plan_of(&[a_repoint_of_the_file(support)]);

    // When each is re-pointed
    let (_, account) = deep_checking(&without, plan).await;
    let stays = the_file_after(&without, a_repoint_of_the_file(support), support).await;
    let with = over("mid = { path = \"../../mid\" }\nkernel = { path = \"../../kernel\" }\n");
    let moves = the_file_after(&with, a_repoint_of_the_file(support), support).await;

    // Then the path follows only where both packages compile, and the note names the one that would not
    assert_eq!(stays, before);
    assert_eq!(moves, "use kernel::config::Settings;\n");
    let notes = the_notes_of(&account).join("\n");
    assert!(
        notes.contains("`kernel`") && notes.contains("`app/whole`"),
        "{notes}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_of_a_test_that_cannot_be_re_pointed_stays_even_through_its_own_package() {
    // Given a package without `kernel`, whose library passes on an item its test names beside another
    let workspace = an_app_declaring(
        "agents = { path = \"../agents\" }\nmid = { path = \"../mid\" }\nregcrate = \"1\"\n",
        "",
        "",
        &[(
            "tests/settings.rs",
            "use app::config::Settings;\nuse app::Roster;\n",
        )],
    );

    // When the test is re-pointed
    let after = the_file_after(&workspace, a_repoint_of_the_file(THE_TEST), THE_TEST).await;

    // Then only the path it can follow is
    assert_eq!(
        after,
        "use app::config::Settings;\nuse agents::roster::Roster;\n"
    );
}
