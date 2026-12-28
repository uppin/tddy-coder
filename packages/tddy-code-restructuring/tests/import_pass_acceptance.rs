//! The import pass behind `extract_module`, against a live rust-analyzer.
//!
//! These cover seven things: defect E1, the D8 alias restoration E1 sits in the path of, the
//! restoration of a name the parent lost to the seam, which E1's fix must not scope away, the
//! grouped-`use` ambiguity, the rebasing of a relative `use` for the deeper module, what the pass
//! does on a server that has only just started, and what it does on one an earlier run has used. Each seam is judged by what `cargo check` says
//! of the tree afterwards. The engine can report success over a `use` line that resolves nothing, so
//! the compiler is the only check it cannot fool.
//!
//! Most of these run against a **settled** server, the warm index the destructure plans were
//! checked against. A server that has only just started reports no unresolved names for a few
//! seconds, so on it the import pass has nothing to act on, and none of these defects appear. The
//! last test here is about that window itself.
//!
//! Load-sensitive: one server at a time, enforced by the harness within a process and by its
//! Bazel target, which runs its tests one at a time and declares the CPUs and memory they take.

mod harness;

use std::ops::RangeInclusive;

use harness::{
    a_crate_whose_alias_only_the_compiler_resolves, a_crate_whose_alias_the_server_resolves,
    a_crate_whose_module_aliases_its_parent_s_type_through_super,
    a_crate_whose_module_imports_its_parent_s_type_through_super,
    a_crate_whose_parent_names_a_trait_the_seam_moves,
    a_workspace_whose_parent_binds_a_module_in_a_group, an_extract_module_of, assert_compiles,
    performing, performing_once_settled, refusal_once_settled_from, resolving_after_a_check_of,
    the_module_named, HOST_MODULE, ORIGIN_LIB, SERVICE_MODULE,
};
use tddy_code_restructuring::apply::apply_workspace_edit_on;
use tddy_code_restructuring::spawn_record::SpawnRecorder;
use tddy_code_restructuring::Reexport;

/// `fn constant() -> u32 { 7 }`: a seam that names nothing at all.
const A_SEAM_NAMING_NOTHING: RangeInclusive<u32> = 17..=19;
/// `fn second(kind: &StartSessionEventKind)`: a seam whose moved code names the parent's alias.
const A_SEAM_NAMING_THE_ALIAS: RangeInclusive<u32> = 21..=23;
/// `fn open_channel() -> mpsc::Sender`: the only use of the parent's grouped `mpsc`.
const A_SEAM_HOLDING_THE_ONLY_USE_OF_MPSC: RangeInclusive<u32> = 11..=13;
/// `pub trait Named { … }`, which the parent goes on naming in an `impl` and a `&dyn`.
const A_SEAM_TAKING_THE_TRAIT: RangeInclusive<u32> = 3..=5;

/// `fn tally(&self, failure: Failure)` in `host.rs`: a seam naming the type `host` imports through
/// `super`.
const A_SEAM_NAMING_THE_PARENT_S_TYPE: RangeInclusive<u32> = 12..=17;

/// `pub(crate) enum Failure { … }` in `service.rs`, with its derive: the type `host.rs` names.
const THE_TYPE_HOST_NAMES_THROUGH_SUPER: RangeInclusive<u32> = 5..=9;
/// `pub fn described() -> u32 { … }` in `service.rs`, below that type.
const THE_FUNCTION_BELOW_IT: RangeInclusive<u32> = 11..=13;

const THE_PARENT_S_ALIAS: &str = "use crate::proto::Event as StartSessionEventKind;";

/// E1: a seam that names nothing needs no import, whatever the rest of the file cannot resolve.
///
/// The alias is unresolved everywhere the parent uses it, and none of those places moves. Today the
/// pass collects unresolved names from the whole file, rebuilds the parent's `use … as …` for the
/// alias and writes it into the new module. The name stays unresolved and the line is written again,
/// until the 512-pass backstop fails the operation. That is every seam of `connection_service.rs`.
#[tokio::test(flavor = "multi_thread")]
async fn extracts_a_seam_naming_nothing_from_a_file_whose_alias_the_server_cannot_resolve() {
    // Given
    let workspace = a_crate_whose_alias_only_the_compiler_resolves();
    let seam = an_extract_module_of(&workspace, ORIGIN_LIB, A_SEAM_NAMING_NOTHING, "constants");

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(ORIGIN_LIB), "constants");
    assert!(
        !module.contains("use "),
        "a seam that names nothing was given imports:\n{module}"
    );
    assert_compiles(&workspace);
}

/// E1: an alias the rebuilt `use` cannot resolve is refused by name, in a bounded number of passes.
///
/// The moved code does name the alias here, and writing the parent's `use … as …` into the module
/// leaves it exactly as unresolved as before. An import that makes no progress has to mark the name
/// unimportable and end the pass. Today it is written again on every pass, and the operation fails
/// only at the backstop, as a server defect that names nothing the plan's author can act on.
#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_seam_naming_an_alias_the_server_cannot_resolve_and_says_which() {
    // Given
    let workspace = a_crate_whose_alias_only_the_compiler_resolves();
    let seam = an_extract_module_of(&workspace, ORIGIN_LIB, A_SEAM_NAMING_THE_ALIAS, "readings");

    // When
    let refusal = refusal_once_settled_from(&workspace, seam).await;

    // Then
    assert!(
        refusal.starts_with("this seam cannot be cut here"),
        "an import that could not make progress was not refused as a seam: {refusal}"
    );
    assert!(
        refusal.contains("`StartSessionEventKind`"),
        "the refusal did not name the alias it could not import: {refusal}"
    );
}

/// The D8 guard: the moved code keeps the alias it was written against, and gets it once.
///
/// rust-analyzer offers only the *unaliased* path, which does not bind `StartSessionEventKind`, so
/// the pass rebuilds the parent's own declaration. Whatever fixes E1 must not stop it doing that.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_alias_the_moved_code_names_exactly_once() {
    // Given
    let workspace = a_crate_whose_alias_the_server_resolves();
    let seam = an_extract_module_of(&workspace, ORIGIN_LIB, A_SEAM_NAMING_THE_ALIAS, "readings");

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(ORIGIN_LIB), "readings");
    assert_eq!(
        module.matches(THE_PARENT_S_ALIAS).count(),
        1,
        "the module did not import the parent's alias exactly once:\n{module}"
    );
    assert_compiles(&workspace);
}

/// A name the parent bound in a grouped `use` is the file's own binding, even once the assist has
/// taken it out of the group.
///
/// `mpsc` could come from `shared::sync` or from `std::sync`. The parent said which one, in
/// `use shared::sync::{mpsc, RwLock};`. But the seam holds the only use, so the assist drops `mpsc`
/// from that group before the import pass asks. The file's remaining imports then point at both
/// candidate modules (`std::sync::Arc` and `shared::sync::RwLock`), and the seam is refused as
/// "could be imported 2 ways". That is `cli_session_manager.rs` and `tokio::sync::{…, mpsc, …}`.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_module_the_parent_bound_in_a_group_the_seam_empties() {
    // Given
    let workspace = a_workspace_whose_parent_binds_a_module_in_a_group();
    let seam = an_extract_module_of(
        &workspace,
        ORIGIN_LIB,
        A_SEAM_HOLDING_THE_ONLY_USE_OF_MPSC,
        "channels",
    );

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(ORIGIN_LIB), "channels");
    assert!(
        module.contains("use shared::sync::mpsc;"),
        "the module did not import the `mpsc` the parent had bound:\n{module}"
    );
    assert_compiles(&workspace);
}

/// The guard on how narrowly E1's fix scopes the pass: a name the *parent* lost to the seam is
/// still restored.
///
/// E1 is fixed by ignoring what the file could not resolve before the cut. What the cut itself
/// strands in the parent is a different thing: the assist leaves `impl Named for Thing` naming a
/// trait that is no longer in scope, and only a `use` in the parent brings it back.
#[tokio::test(flavor = "multi_thread")]
async fn imports_into_the_parent_a_trait_the_seam_moved_out_from_under_it() {
    // Given
    let workspace = a_crate_whose_parent_names_a_trait_the_seam_moves();
    let seam = an_extract_module_of(&workspace, ORIGIN_LIB, A_SEAM_TAKING_THE_TRAIT, "naming");

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let lib = workspace.read(ORIGIN_LIB);
    assert!(
        lib.contains("use crate::naming::Named;"),
        "the parent was not given back the trait it still names:\n{lib}"
    );
    assert_compiles(&workspace);
}

/// A relative `use` the parent wrote is rebased for the module the seam becomes, which is one level
/// deeper.
///
/// `host.rs` binds `use super::Failure;`. Written verbatim into `mod tallying` inside `host`, that
/// `super` is `host`, not `service`. That is plan 05a on `svc_spawn_split_agent.rs` and its
/// `use super::SplitStartFailure;`.
///
/// A guard, not a reproduction: here rust-analyzer offers `super::super::Failure` itself, so the
/// pass never falls back to the parent's declaration. The alias test below is the one that goes
/// through a reconstruction.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_parent_s_type_the_moved_code_names_through_super() {
    // Given
    let workspace = a_crate_whose_module_imports_its_parent_s_type_through_super();
    let seam = an_extract_module_of(
        &workspace,
        HOST_MODULE,
        A_SEAM_NAMING_THE_PARENT_S_TYPE,
        "tallying",
    );

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(HOST_MODULE), "tallying");
    assert!(
        module.contains("use super::super::Failure;"),
        "the module was not given the parent's `super::Failure`, one level deeper:\n{module}"
    );
    assert_compiles(&workspace);
}

/// The pass judges the seam against the tree, not against a text an earlier run left the server
/// holding.
///
/// `tddy-index-daemon` keeps one server per root and a backend per request. A `check --deep`
/// rehearses its plan through an overlay, so every operation after its first opens its file with
/// text only the overlay holds. Here that text moves `Failure` out to a `mod failures;` whose file
/// exists only in the overlay. The check writes nothing and closes nothing, so the server goes on
/// holding that text as `service.rs`, and there `Failure` is declared nowhere. The next request's
/// seam names it through `use super::super::Failure;`, a path that is right for the tree, and the
/// pass refuses it: "left 4 unresolved occurrence(s) of it, where there were 3". That is plan 05 on
/// `svc_spawn_split_agent.rs` after a check of plan 01 on `connection_service.rs`.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_parent_s_type_on_a_server_an_earlier_check_rehearsed_its_parent_on() {
    // Given
    let workspace = a_crate_whose_module_imports_its_parent_s_type_through_super();
    let mut failures_to_a_file = an_extract_module_of(
        &workspace,
        SERVICE_MODULE,
        THE_TYPE_HOST_NAMES_THROUGH_SUPER,
        "failures",
    );
    failures_to_a_file.reexport = Some(Reexport::Glob);
    failures_to_a_file.to_file = true;
    let mut describing = an_extract_module_of(
        &workspace,
        SERVICE_MODULE,
        THE_FUNCTION_BELOW_IT,
        "describing",
    );
    describing.reexport = Some(Reexport::Glob);
    let seam = an_extract_module_of(
        &workspace,
        HOST_MODULE,
        A_SEAM_NAMING_THE_PARENT_S_TYPE,
        "tallying",
    );

    // When
    let edit = resolving_after_a_check_of(&workspace, &[failures_to_a_file, describing], seam)
        .await
        .unwrap_or_else(|refusal| panic!("the seam was refused: {refusal}"));

    // Then
    apply_workspace_edit_on(
        &tddy_fs_testing::DiskFs,
        &tddy_workspace_bins::git_stub::git_program(),
        workspace.path(),
        &edit,
        &SpawnRecorder::discard(),
    )
    .expect("the resolved edit applies");
    let module = the_module_named(&workspace.read(HOST_MODULE), "tallying");
    assert!(
        module.contains("use super::super::Failure;"),
        "the module was not given the parent's `super::Failure`, one level deeper:\n{module}"
    );
    assert_compiles(&workspace);
}

/// The same, where the parent binds its parent's type under an alias:
/// `use super::Failure as HostFailure;`. The alias reconstruction is rebased the same way.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_parent_s_alias_of_a_type_it_reaches_through_super() {
    // Given
    let workspace = a_crate_whose_module_aliases_its_parent_s_type_through_super();
    let seam = an_extract_module_of(
        &workspace,
        HOST_MODULE,
        A_SEAM_NAMING_THE_PARENT_S_TYPE,
        "tallying",
    );

    // When
    performing_once_settled(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(HOST_MODULE), "tallying");
    assert!(
        module.contains("use super::super::Failure as HostFailure;"),
        "the module was not given the parent's alias, one level deeper:\n{module}"
    );
    assert_compiles(&workspace);
}

/// The import pass runs against names the server can actually judge, even on a server that has
/// only just started.
///
/// This is the same fixture and seam as the D8 guard, handed to the engine as `tddy-tools
/// restructure` hands it over cold. The engine treats a non-null hover as "ready", and it gets one
/// seconds before the server flags any name as unresolved. So the pass finds nothing to import, and
/// the operation reports success over a module that does not compile. This has the same cause as
/// E2's `req: _` (readiness declared before the server has settled), and it is the reason every
/// other test in this file runs settled.
#[tokio::test(flavor = "multi_thread")]
async fn imports_the_alias_the_moved_code_names_on_a_server_that_has_only_just_started() {
    // Given
    let workspace = a_crate_whose_alias_the_server_resolves();
    let seam = an_extract_module_of(&workspace, ORIGIN_LIB, A_SEAM_NAMING_THE_ALIAS, "readings");

    // When
    performing(&workspace, seam).await;

    // Then
    let module = the_module_named(&workspace.read(ORIGIN_LIB), "readings");
    assert_eq!(
        module.matches(THE_PARENT_S_ALIAS).count(),
        1,
        "the module did not import the parent's alias exactly once:\n{module}"
    );
    assert_compiles(&workspace);
}
