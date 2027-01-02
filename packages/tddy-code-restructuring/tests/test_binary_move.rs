//! Moving a test binary to the crate whose code it exercises.
//!
//! `tddy-daemon` is 58,693 lines, of which 2,377 are production code; the rest is 139 integration
//! test binaries, and **122 of them do not test that crate**. They stayed behind through ten
//! `#unbundle` nodes because `tddy-daemon/src/lib.rs` re-exports 82 modules from
//! `tddy-session-lifecycle` — which re-exports 49 of those from ten further crates — so every suite
//! goes on compiling wherever it sits.
//!
//! `move_module_to_crate` cannot help: `source_crate_of` requires `<crate>/src/<module>.rs`. This
//! operation admits the other shape, and is simpler for two reasons — cargo auto-discovers
//! `tests/*.rs`, so there is no `mod` declaration to remove, and nothing can reference a test
//! binary, so there is no facade.

use tddy_code_restructuring::registry::Workspace;
use tddy_code_restructuring::{
    read_test_binary_move, resolve_test_binary_move, Anchor, FileEdit, Overlay, Plan, Reexport,
    RefactorKind, WorkspaceEdit,
};

fn a_plan_line(op: &str, file: &str, extra: &str) -> String {
    format!(
        r#"{{"op":"{op}","anchor":{{"kind":"symbol","file":"{file}","path":"whatever"}}{extra}}}"#
    )
}

fn parsed(line: &str) -> Result<Plan, String> {
    let text = format!("{{\"v\":1,\"snapshot\":{{}}}}\n{line}\n");
    Plan::parse(&text).map_err(|e| e.to_string())
}

/// AC3 — a facade is refused, and the refusal says why it is meaningless rather than unsupported.
///
/// A plan author who has just written five `move_module_to_crate` operations with
/// `reexport: "glob"` will reach for it here by analogy. The distinction is not that the operation
/// declines to write one — it is that **nothing can reference a test binary**, so there is no caller
/// a facade could keep resolving.
#[test]
fn refuses_a_facade_for_a_test_binary() {
    // Given a plan asking for one
    let line = a_plan_line(
        "move_test_binary_to_crate",
        "packages/tddy-daemon/tests/session_room_acceptance.rs",
        r#","to":"packages/tddy-session-lifecycle","reexport":"glob""#,
    );

    // When it is parsed
    let refusal = parsed(&line).expect_err("a facade for a test binary is refused");

    // Then the refusal explains the shape, not just the rule
    assert!(
        refusal.contains("nothing can reference a test binary"),
        "the refusal does not say why a facade is meaningless here: {refusal}"
    );
}

/// The destination is the whole point of the operation, so its absence is a plan defect.
#[test]
fn refuses_a_move_with_no_destination() {
    // Given a plan that names no `to`
    let line = a_plan_line(
        "move_test_binary_to_crate",
        "packages/tddy-daemon/tests/session_room_acceptance.rs",
        "",
    );

    // When it is parsed
    let refusal = parsed(&line).expect_err("a move with no destination is refused");

    // Then it names the field
    assert!(
        refusal.contains("needs `to`"),
        "the refusal does not name the missing field: {refusal}"
    );
}

/// A plan naming a real test binary parses, so the refusals above are about their own cases.
#[test]
fn accepts_a_test_binary_with_a_destination() {
    // Given a well-formed move
    let line = a_plan_line(
        "move_test_binary_to_crate",
        "packages/tddy-daemon/tests/session_room_acceptance.rs",
        r#","to":"packages/tddy-session-lifecycle""#,
    );

    // When it is parsed
    let plan = parsed(&line).expect("a well-formed test-binary move parses");

    // Then the operation survives into the plan
    assert_eq!(plan.ops[0].op, RefactorKind::MoveTestBinaryToCrate);
    assert_eq!(plan.ops[0].reexport, None::<Reexport>);
}

/// AC4 — an anchor under `src/` is a module move, and is refused rather than approximated.
///
/// The two operations exist separately *because* the path shapes differ; admitting the wrong one
/// would produce an edit neither operation's rules cover — a module left declared by a crate root
/// that no longer holds it.
#[test]
fn refuses_an_anchor_that_is_not_a_test_binary() {
    // Given an anchor under `src/`
    let directory = tempfile::tempdir().expect("a temporary directory");
    let overlay = Overlay::new();
    let workspace = Workspace {
        root: directory.path(),
        overlay: &overlay,
        fs: &tddy_fs_testing::DiskFs,
    };
    let op = tddy_code_restructuring::RefactorOp {
        id: None,
        op: RefactorKind::MoveTestBinaryToCrate,
        anchor: Anchor::Symbol {
            file: "packages/tddy-daemon/src/runtime.rs".to_string(),
            path: "runtime".to_string(),
        },
        name: None,
        to: Some("packages/tddy-session-lifecycle".to_string()),
        variant: None,
        with_private_deps: false,
        reexport: None,
        to_file: false,
        also: Vec::new(),
        group: None,
        type_: None,
        expr: None,
        order: Vec::new(),
        canonical_paths: false,
        to_type: None,
        callee: None,
        action: None,
    };

    // When the move is read
    let refusal = read_test_binary_move(&workspace, &op)
        .expect_err("an anchor under `src/` is not a test binary");

    // Then it names the shape it wanted
    assert!(
        refusal.to_string().contains("tests/"),
        "the refusal does not name the shape it expected: {refusal}"
    );
}

/// A `mod` the moved test declares is that binary's own module, not a crate it depends on.
///
/// Six suites under `packages/tddy-daemon/tests/` open with `mod common;` and then reach their
/// helpers as `common::…`. Cargo compiles each `tests/*.rs` as a crate root of its own, so that
/// path names an item of the binary itself — `tests/common/mod.rs` — exactly as `crate::` does.
/// Resolving it as an extern crate is a category error, and it refused a correct plan: `common` is
/// declared in no manifest, so the carry-across had nothing to find.
#[test]
fn leaves_a_module_the_moved_test_declares_itself_out_of_the_destination() {
    // Given a test binary that declares `mod common;` and reaches both it and a real crate
    let directory = a_workspace_whose_moved_test_declares_a_module();
    let overlay = Overlay::new();
    let workspace = Workspace {
        root: directory.path(),
        overlay: &overlay,
        fs: &tddy_fs_testing::DiskFs,
    };
    let moving = read_test_binary_move(&workspace, &a_move_of(MOVED_TEST, DESTINATION))
        .expect("the anchor is a test binary");

    // When the move is resolved
    let edit = resolve_test_binary_move(&workspace, &moving)
        .expect("a test declaring a module of its own resolves");

    // Then the destination gains only the crate the test genuinely names
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")),
        "\n[dev-dependencies]\ntokio = { version = \"1\" }\n",
        "the module the moved test declares itself was read as an extern crate"
    );
}

const MOVED_TEST: &str = "packages/daemon/tests/claude_cli_permission_mode_acceptance.rs";
const DESTINATION: &str = "packages/session-lifecycle";

/// Two crates and the test moving between them: the daemon whose library merely re-exports
/// `claude_cli`, and the crate that defines it.
///
/// The moved test names three things, and the pass owes each a different answer: `common`, its own
/// module, which is not a dependency at all; `daemon::claude_cli`, a facade to be re-pointed at the
/// destination; and `tokio`, a dev-dependency that has to travel.
fn a_workspace_whose_moved_test_declares_a_module() -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("a temporary directory");

    for (relative, text) in [
        (
            "packages/daemon/Cargo.toml",
            "[package]\nname = \"daemon\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nsession-lifecycle = { path = \"../session-lifecycle\" }\n\n\
             [dev-dependencies]\ntokio = { version = \"1\" }\n",
        ),
        (
            "packages/daemon/src/lib.rs",
            "//! The crate the suite is leaving, which only passes `claude_cli` on.\n\n\
             pub use session_lifecycle::claude_cli;\n",
        ),
        (
            "packages/daemon/tests/common/mod.rs",
            "//! Helpers the suites share, compiled into each one that declares it.\n\n\
             pub const PTY_STUB_OUTPUT: &str = \"ready\";\n\n\
             pub fn a_capture_showing(output: &str) -> String {\n    output.to_string()\n}\n",
        ),
        (
            MOVED_TEST,
            "mod common;\n\n\
             use common::{a_capture_showing, PTY_STUB_OUTPUT};\n\
             use daemon::claude_cli::PermissionMode;\n\
             use tokio::time::Duration;\n\n\
             #[test]\nfn reports_the_mode_it_was_launched_with() {\n    \
             assert_eq!(\n        \
             PermissionMode::of(&a_capture_showing(PTY_STUB_OUTPUT), Duration::ZERO),\n        \
             PermissionMode::Plan,\n    );\n}\n",
        ),
        (
            "packages/session-lifecycle/Cargo.toml",
            "[package]\nname = \"session-lifecycle\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "packages/session-lifecycle/src/lib.rs",
            "//! The crate that defines what the suite exercises.\n\npub mod claude_cli;\n",
        ),
    ] {
        let absolute = directory.path().join(relative);
        std::fs::create_dir_all(absolute.parent().expect("a parent directory"))
            .expect("the directory is created");
        std::fs::write(absolute, text).expect("the file is written");
    }
    directory
}

fn a_move_of(source: &str, to: &str) -> tddy_code_restructuring::RefactorOp {
    tddy_code_restructuring::RefactorOp {
        id: None,
        op: RefactorKind::MoveTestBinaryToCrate,
        anchor: Anchor::Symbol {
            file: source.to_string(),
            path: "whatever".to_string(),
        },
        name: None,
        to: Some(to.to_string()),
        variant: None,
        with_private_deps: false,
        reexport: None,
        to_file: false,
        also: Vec::new(),
        group: None,
        type_: None,
        expr: None,
        order: Vec::new(),
        canonical_paths: false,
        to_type: None,
        callee: None,
        action: None,
    }
}

/// The text one file gains from a resolved edit, which for a manifest is its new dependency lines.
fn added_to(edit: &WorkspaceEdit, path: &str) -> String {
    edit.changes
        .iter()
        .filter_map(|change| match change {
            FileEdit::Change {
                path: changed,
                edits,
            } if changed == path => Some(edits),
            _ => None,
        })
        .flatten()
        .map(|edit| edit.new_text.clone())
        .collect()
}

/// A path written inside a function body is an extern-crate path once the file leaves the crate.
///
/// This is where a test binary parts company with a module move. A module keeps its own `crate::`,
/// so an in-body path means the same thing after the move and is deliberately left alone. A test
/// binary takes the *whole* file out, and `daemon::project_storage` in a body names a crate the
/// destination need not depend on at all — 110 such paths survived the first pass over this
/// workspace, in files whose `use` headers were re-pointed perfectly.
#[test]
fn re_points_a_crate_path_the_moved_test_writes_inside_a_function_body() {
    // Given a suite reaching the daemon from a body, where there is no `use` declaration to rewrite
    let directory = a_workspace_whose_moved_test_reads(
        r#"use daemon::claude_cli::PermissionMode;

#[test]
fn records_the_project_it_was_launched_in() {
    daemon::project_storage::add_project("demo");
    assert_eq!(PermissionMode::Plan, PermissionMode::Plan);
}
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then the body path names the crate that defines what it reaches, as the header already did
    assert_eq!(
        moved,
        r#"use session_lifecycle::claude_cli::PermissionMode;

#[test]
fn records_the_project_it_was_launched_in() {
    session_lifecycle::project_storage::add_project("demo");
    assert_eq!(PermissionMode::Plan, PermissionMode::Plan);
}
"#
    );
}

/// A `use` inside `mod tests { … }` is indented, which is the one thing the header scanner rejects.
///
/// `packages/tddy-daemon-kernel/tests/relay_mode_acceptance.rs` opens its inline module with
/// `use tddy_daemon::config::RelayConfig;`. Left alone it is a declaration naming a crate the
/// destination does not depend on — the same defect as the header case, hidden one indent deeper.
#[test]
fn re_points_a_use_declaration_inside_a_nested_module() {
    // Given a `use` indented inside an inline module, which the header pass does not see
    let directory = a_workspace_whose_moved_test_reads(
        r#"mod tests {
    use daemon::claude_cli::PermissionMode;

    #[test]
    fn reports_the_mode_it_was_launched_with() {
        assert_eq!(PermissionMode::Plan, PermissionMode::Plan);
    }
}
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then it is re-pointed exactly as a top-level one would be
    assert_eq!(
        moved,
        r#"mod tests {
    use session_lifecycle::claude_cli::PermissionMode;

    #[test]
    fn reports_the_mode_it_was_launched_with() {
        assert_eq!(PermissionMode::Plan, PermissionMode::Plan);
    }
}
"#
    );
}

/// Prose naming a crate the file no longer uses is the debt this operation is paying off.
///
/// A moved suite's `//!` header describes what it exercises, and after the move the daemon is not
/// it. The path resolves through the same walk as a declaration, so the comment and the code cannot
/// drift apart.
#[test]
fn re_points_a_crate_path_named_in_a_doc_comment() {
    // Given a module comment naming the facade the suite reached its subject through
    let directory = a_workspace_whose_moved_test_reads(
        r#"//! Exercising `daemon::claude_cli`, a module the daemon only passes on.

#[test]
fn reports_the_mode_it_was_launched_with() {}
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then the prose names the crate that defines it
    assert_eq!(
        moved,
        r#"//! Exercising `session_lifecycle::claude_cli`, a module the daemon only passes on.

#[test]
fn reports_the_mode_it_was_launched_with() {}
"#
    );
}

/// A group in prose is not a declaration, so it is not rewritten.
///
/// `use daemon::{a, b};` is split where two crates define its members. A sentence saying the suite once
/// consumed `daemon::{sandbox_session, tool_engine}` has no declaration to split, and one name cannot
/// stand for both answers.
#[test]
fn leaves_a_group_named_in_a_comment_alone_without_refusing_the_move() {
    // Given a comment naming a group, above a declaration that does resolve
    let directory = a_workspace_whose_moved_test_reads(
        r#"//! It consumed `daemon::{claude_cli, project_storage}` before the carve.

use daemon::claude_cli::PermissionMode;
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then the declaration is re-pointed and the sentence is left as written
    assert_eq!(
        moved,
        r#"//! It consumed `daemon::{claude_cli, project_storage}` before the carve.

use session_lifecycle::claude_cli::PermissionMode;
"#
    );
}

/// Text inside a string literal is data the suite asserts on, not a path the compiler resolves.
///
/// A suite that checks an error message naming a module would start failing on its own fixture if
/// the crate name in it were rewritten, and the rewrite would be wrong: the message is produced by
/// whatever emits it, not by this file's imports.
#[test]
fn leaves_a_crate_path_inside_a_string_literal_alone() {
    // Given a suite asserting on a message that names the daemon
    let directory = a_workspace_whose_moved_test_reads(
        r#"use daemon::claude_cli::PermissionMode;

#[test]
fn names_the_crate_the_mode_was_read_from() {
    assert_eq!(PermissionMode::Plan.source(), "daemon::claude_cli");
}
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then only the declaration moves
    assert_eq!(
        moved,
        r#"use session_lifecycle::claude_cli::PermissionMode;

#[test]
fn names_the_crate_the_mode_was_read_from() {
    assert_eq!(PermissionMode::Plan.source(), "daemon::claude_cli");
}
"#
    );
}

/// A crate only a body path names still has to be declared, or the moved suite does not compile.
///
/// The dependency question and the rewrite question have the same answer for every occurrence, so
/// they are answered in the same pass: a path re-pointed at `host-service` is a path that needs
/// `host-service` in the destination's `[dev-dependencies]`.
#[test]
fn gives_the_destination_a_dependency_for_a_crate_only_a_body_path_names() {
    // Given a suite whose only reference to the host registry is inside a body
    let directory = a_workspace_whose_moved_test_reads(
        r#"#[test]
fn registers_the_host_it_was_given() {
    daemon::host_registry::register("localhost");
}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination declares the crate that body path now names
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")),
        "\n[dev-dependencies]\nhost-service = { path = \"../host-service\" }\n"
    );
}

/// A crate the moved test names without ever importing it still has to be declared.
///
/// `packages/tddy-daemon/tests/remote_git_livekit_acceptance.rs` writes `tddy_github::GitHubUser`
/// in a return type, `tddy_connectrpc::connect_router` in a `let` and `axum::serve` in a statement,
/// and declares none of the three. Collected from the `use` header alone, the destination gained a
/// line for none of them either, and the moved suite stopped compiling on `E0433` — the mirror of
/// the re-pointing defect, in the same file.
#[test]
fn gives_the_destination_a_dependency_for_a_crate_named_only_in_a_signature() {
    // Given a suite whose only mention of the kernel is a return type and the call under it
    let directory = a_workspace_whose_moved_test_reads(
        r#"fn a_configured_relay() -> daemon_kernel::relay::Relay {
    daemon_kernel::relay::Relay::new()
}

#[test]
fn builds_the_relay_it_was_configured_with() {
    let _ = a_configured_relay();
}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination declares the crate those positions name
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")),
        "\n[dev-dependencies]\ndaemon-kernel = { path = \"../daemon-kernel\" }\n"
    );
}

/// A crate from a registry is collected by the same rule, and its line is copied rather than
/// authored.
///
/// `axum` is one of the three the header pass missed, and it is not one of this workspace's own —
/// so a pass that recognised crates by the shape of their names would have left it out, and one
/// that authored its line would have invented a version. The manifest that already declares it is
/// the only source for either.
#[test]
fn gives_the_destination_a_registry_crate_the_moved_test_names_in_a_body() {
    // Given a suite that reaches an asynchronous helper without importing it
    let directory = a_workspace_whose_moved_test_reads(
        r#"#[test]
fn waits_for_the_deadline_it_was_given() {
    tokio::time::sleep(tokio::time::Duration::ZERO);
}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination gains the line the daemon declares, version and all
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")),
        "\n[dev-dependencies]\ntokio = { version = \"1\" }\n"
    );
}

/// A name a `use` brings into scope is an imported module, not a crate of the same name.
///
/// After `use daemon_kernel::config;` every later `config::…` reaches the kernel's module — and
/// `config` is also a crate the daemon depends on, so a pass that read path heads without tracking
/// what the file binds would declare a dependency on a crate the suite never names. A wrong
/// dependency line is a manifest edit nobody notices, which is why the binding is tracked.
#[test]
fn leaves_a_module_a_use_declaration_binds_out_of_the_destination() {
    // Given a suite reaching a module it imported, under a name the daemon also depends on
    let directory = a_workspace_whose_moved_test_reads(
        r#"use daemon_kernel::config;

#[test]
fn reads_the_relay_it_was_configured_with() {
    let _ = config::Relay::default();
}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then only the crate the declaration opens with travels
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")),
        "\n[dev-dependencies]\ndaemon-kernel = { path = \"../daemon-kernel\" }\n"
    );
}

/// A crate named in a comment is prose, and prose is no reason to depend on anything.
///
/// The sentence is still re-pointed — a comment naming a crate the file no longer uses is the debt
/// this operation pays off — but what a suite *says* it once exercised and what it compiles against
/// are different facts, and only the second is a dependency.
#[test]
fn leaves_a_crate_named_only_in_a_comment_out_of_the_destination() {
    // Given a suite whose only mention of the kernel is a sentence about its history
    let directory = a_workspace_whose_moved_test_reads(
        r#"//! It was written against `daemon_kernel::relay` before the kernel grew one of its own.

#[test]
fn reports_the_mode_it_was_launched_with() {}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination's manifest is not touched at all
    assert_eq!(added_to(&edit, &format!("{DESTINATION}/Cargo.toml")), "");
}

/// A crate named inside a string literal is data the suite asserts on, not a path it resolves.
///
/// The message is produced by whatever emits it. A suite checking that the kernel appears in an
/// error is not compiled against the kernel, and declaring one because a fixture spells it would
/// make every asserted string a dependency.
#[test]
fn leaves_a_crate_named_only_in_a_string_literal_out_of_the_destination() {
    // Given a suite asserting on a message that spells a crate path
    let directory = a_workspace_whose_moved_test_reads(
        r#"#[test]
fn names_the_module_the_relay_came_from() {
    assert_eq!(reported_origin(), "daemon_kernel::relay");
}

fn reported_origin() -> String {
    String::new()
}
"#,
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination's manifest is not touched at all
    assert_eq!(added_to(&edit, &format!("{DESTINATION}/Cargo.toml")), "");
}

/// Members of one group that different crates define each get a `use` of their own.
#[test]
fn splits_a_group_whose_members_different_crates_define() {
    // Given a suite that imports two of the daemon's modules at once, defined in two crates
    let directory =
        a_workspace_whose_moved_test_reads("use daemon::{claude_cli, host_registry};\n");

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then each one is imported from the crate that defines it
    assert_eq!(
        moved,
        "use session_lifecycle::claude_cli;\nuse host_service::host_registry;\n"
    );
}

/// What a split group reaches is depended on like any other path the test writes.
#[test]
fn gives_the_destination_a_dependency_for_every_crate_a_group_reaches() {
    // Given a suite that reaches another crate through a group only
    let directory =
        a_workspace_whose_moved_test_reads("use daemon::{claude_cli, host_registry};\n");

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination depends on that crate, and not on the one the test left
    let gained = added_to(&edit, &format!("{DESTINATION}/Cargo.toml"));
    assert!(
        gained.contains("host-service = ") && !gained.contains("daemon = "),
        "the destination gained: {gained}"
    );
}

/// A group one crate defines whole keeps its shape: only the crate in front of it changes.
#[test]
fn keeps_a_group_one_crate_defines_whole() {
    // Given a suite that imports two modules of one crate at once, over several lines
    let directory = a_workspace_whose_moved_test_reads(
        "use daemon::{\n    claude_cli::{Mode, PermissionMode as Permission},\n    project_storage,\n};\n",
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then the group is as it was, behind the defining crate's name
    assert_eq!(
        moved,
        "use session_lifecycle::{\n    claude_cli::{Mode, PermissionMode as Permission},\n    project_storage,\n};\n"
    );
}

/// What the origin defines itself stays in the group, and the destination depends on the origin.
#[test]
fn leaves_the_members_the_origin_defines_in_the_group() {
    // Given a suite that imports the daemon itself, an item of its own and one it passes on
    let directory =
        a_workspace_whose_moved_test_reads("use daemon::{self, run_daemon, claude_cli::Mode};\n");

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then only the item passed on leaves the group
    assert_eq!(
        the_moved_test_after_resolving(&directory),
        "use daemon::{self, run_daemon};\nuse session_lifecycle::claude_cli::Mode;\n"
    );
    // And the destination can still reach the daemon
    let gained = added_to(&edit, &format!("{DESTINATION}/Cargo.toml"));
    assert!(
        gained.contains("daemon = "),
        "the destination gained: {gained}"
    );
}

/// A member the origin passes on from a published crate goes to that crate.
#[test]
fn splits_a_member_a_published_crate_defines_out_of_a_group() {
    // Given a suite whose group reaches a published crate through the daemon
    let directory = a_workspace_whose_moved_test_reads(
        "use daemon::{builder::ConfigBuilder, claude_cli::Mode};\n",
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the published crate is named
    assert_eq!(
        the_moved_test_after_resolving(&directory),
        "use config::builder::ConfigBuilder;\nuse session_lifecycle::claude_cli::Mode;\n"
    );
    // And the destination gets the line the daemon has for it
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")).trim(),
        "[dev-dependencies]\nconfig = { version = \"0.14\" }"
    );
}

/// A group is split wherever it is declared, and each line keeps the place and the names it had.
#[test]
fn splits_a_group_inside_a_nested_module_with_its_aliases_and_globs() {
    // Given a group inside a nested module, with a nested group, an alias and a glob
    let directory = a_workspace_whose_moved_test_reads(
        "mod tests {\n    use daemon::{claude_cli::{self as cli, *}, host_registry::Host as Registered};\n}\n",
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then every name is still bound where it was
    assert_eq!(
        moved,
        "mod tests {\n    use session_lifecycle::claude_cli as cli;\n    use session_lifecycle::claude_cli::*;\n    use host_service::host_registry::Host as Registered;\n}\n"
    );
}

/// A glob of the crate the test leaves has no list of names to resolve, so it is the plan author's.
#[rstest::rstest]
#[case::alone("use daemon::*;\n")]
#[case::in_a_group("use daemon::{claude_cli, *};\n")]
fn refuses_everything_the_origin_passes_on_at_once(#[case] text: &str) {
    // Given a suite that imports all of the daemon
    let directory = a_workspace_whose_moved_test_reads(text);

    // When the move is resolved
    let refusal = the_refused_move_in(&directory);

    // Then the refusal asks for the names the suite uses
    assert!(
        refusal.contains("`daemon::*`") && refusal.contains("name the paths the test uses"),
        "the refusal does not say what to do about the glob: {refusal}"
    );
}

/// A comment between the members has no place of its own once the group is split.
#[test]
fn refuses_a_group_with_a_comment_between_its_members() {
    // Given a group whose second member is explained
    let directory = a_workspace_whose_moved_test_reads(
        "use daemon::{\n    claude_cli,\n    // Where the hosts are kept.\n    host_registry,\n};\n",
    );

    // When the move is resolved
    let refusal = the_refused_move_in(&directory);

    // Then it is left to the plan author rather than guessed at
    assert!(
        refusal.contains("this operation cannot read"),
        "the refusal does not say that the group cannot be read: {refusal}"
    );
}

/// The module files a suite declares are shared with the suites that stay, so they stay too.
#[test]
fn places_the_module_files_the_moved_test_declares_where_they_are() {
    // Given a suite with one module file of its own, and one it places itself
    let directory = a_workspace_whose_moved_test_reads(
        "#[allow(dead_code)]\npub(crate) mod support;\n#[path = \"support/recipe.rs\"]\nmod recipe;\n",
    );
    a_file_in(&directory, "packages/daemon/tests/support/mod.rs", "");
    a_file_in(&directory, "packages/daemon/tests/support/recipe.rs", "");

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then it reads both from the crate it left
    assert_eq!(
        moved,
        "#[allow(dead_code)]\n#[path = \"../../daemon/tests/support/mod.rs\"]\npub(crate) mod support;\n\
         #[path = \"../../daemon/tests/support/recipe.rs\"]\nmod recipe;\n"
    );
}

/// The destination compiles the module files too, and the files those declare.
#[test]
fn gives_the_destination_a_dependency_for_every_crate_a_module_file_names() {
    // Given a module file that names the daemon, and one below it that names two more crates
    let directory = a_workspace_whose_moved_test_reads("mod support;\n");
    a_file_in(
        &directory,
        "packages/daemon/tests/support/mod.rs",
        "pub mod hosts;\n\npub fn a_mode() -> daemon::claude_cli::Mode {\n    todo!()\n}\n",
    );
    a_file_in(
        &directory,
        "packages/daemon/tests/support/hosts.rs",
        "use tokio::time::Duration;\n\npub enum Kind {\n    One,\n}\nuse Kind::*;\n\n\
         pub fn a_host(_: Duration) -> host_service::host_registry::Host {\n    todo!()\n}\n",
    );

    // When the move is resolved
    let edit = the_resolved_move_in(&directory);

    // Then the destination depends on all three, and on nothing the files define themselves
    assert_eq!(
        added_to(&edit, &format!("{DESTINATION}/Cargo.toml")).trim(),
        "[dev-dependencies]\ndaemon = { path = \"../daemon\" }\n\
         host-service = { path = \"../host-service\" }\ntokio = { version = \"1\" }"
    );
}

/// What Rust could not find from the destination is refused before anything is written.
#[rstest::rstest]
#[case::a_file_that_is_not_there(
    "mod missing;\n",
    "`mod missing;` leads to neither `missing.rs` nor `missing/mod.rs`"
)]
#[case::a_file_whose_own_files_would_be_lost(
    "mod hosts;\n",
    "`packages/daemon/tests/hosts.rs` declares module files of its own"
)]
#[case::a_file_declared_inside_an_inline_module(
    "mod outer {\n    mod inner;\n}\n",
    "declares `mod inner;` inside its inline module `outer`"
)]
fn refuses_a_module_file_the_moved_test_could_not_read(#[case] text: &str, #[case] reason: &str) {
    // Given a suite declaring it, beside a module `hosts` whose own file is under `hosts/`
    let directory = a_workspace_whose_moved_test_reads(text);
    a_file_in(&directory, "packages/daemon/tests/hosts.rs", "mod fake;\n");
    a_file_in(&directory, "packages/daemon/tests/hosts/fake.rs", "");
    a_file_in(&directory, "packages/daemon/tests/outer/inner.rs", "");

    // When the move is resolved
    let refusal = the_refused_move_in(&directory);

    // Then the refusal names the module and says what is wrong with it
    assert!(refusal.contains(reason), "{refusal}");
}

/// A crate whose name merely opens with the origin's is another crate, and not this pass's to touch.
///
/// `tddy-daemon-kernel` is a real crate in this workspace and 8 of the 95 suites in the first plan
/// name it. Read as a prefix of `tddy_daemon`, a grouped `tddy_daemon_kernel::{…}` refuses the move
/// on a rule about a declaration it is not — and the quieter half is worse: `daemon_kernel::x` is
/// re-pointed at whatever defines the *daemon's* module `x`, which is a crate it never named.
#[test]
fn leaves_a_crate_whose_name_merely_opens_with_the_origins_alone() {
    // Given a suite naming the kernel, whose extern name has the daemon's as a prefix
    let directory = a_workspace_whose_moved_test_reads(
        r#"use daemon_kernel::{config, relay};

#[test]
fn reads_the_relay_it_was_configured_with() {
    daemon_kernel::claude_cli::PermissionMode::Plan;
}
"#,
    );

    // When the move is resolved
    let moved = the_moved_test_after_resolving(&directory);

    // Then every path it writes is left exactly as written
    assert_eq!(
        moved,
        r#"use daemon_kernel::{config, relay};

#[test]
fn reads_the_relay_it_was_configured_with() {
    daemon_kernel::claude_cli::PermissionMode::Plan;
}
"#
    );
}

/// Three crates and the suite moving between them: the daemon, which defines none of what the test
/// reaches; the crate it passes `claude_cli` and `project_storage` on from, which is where the test
/// is going; and a third that defines `host_registry`, which the destination has to gain a
/// dependency on.
///
/// The daemon also declares two crates no facade is involved in: `config`, whose name a module of
/// the kernel shares, and `tokio`, which comes from a registry rather than from this workspace.
/// Both are how a collected name is tested for being a crate at all — a name the daemon declares
/// nowhere is not one, so a rule about what to leave alone can only be pinned by a name it does.
///
/// The moved test's own text is the scenario, so each test writes the file it is about.
fn a_workspace_whose_moved_test_reads(text: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir().expect("a temporary directory");

    for (relative, contents) in [
        (
            "packages/daemon/Cargo.toml",
            "[package]\nname = \"daemon\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nsession-lifecycle = { path = \"../session-lifecycle\" }\n\
             host-service = { path = \"../host-service\" }\n\
             daemon-kernel = { path = \"../daemon-kernel\" }\n\
             config = { version = \"0.14\" }\n\n\
             [dev-dependencies]\ntokio = { version = \"1\" }\n",
        ),
        (
            "packages/daemon/src/lib.rs",
            "//! The crate the suite is leaving, which defines none of what it reaches.\n\n\
             pub use config::builder;\n\
             pub use host_service::host_registry;\n\
             pub use session_lifecycle::{claude_cli, project_storage};\n",
        ),
        (MOVED_TEST, text),
        (
            "packages/session-lifecycle/Cargo.toml",
            "[package]\nname = \"session-lifecycle\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "packages/session-lifecycle/src/lib.rs",
            "//! The crate that defines what the suite exercises.\n\n\
             pub mod claude_cli;\npub mod project_storage;\n",
        ),
        (
            "packages/host-service/Cargo.toml",
            "[package]\nname = \"host-service\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "packages/host-service/src/lib.rs",
            "//! The crate that defines the host registry.\n\npub mod host_registry;\n",
        ),
        (
            "packages/daemon-kernel/Cargo.toml",
            "[package]\nname = \"daemon-kernel\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "packages/daemon-kernel/src/lib.rs",
            "//! A crate whose extern name opens with the daemon's, and is not the daemon.\n\n\
             pub mod claude_cli;\npub mod config;\npub mod relay;\n",
        ),
    ] {
        let absolute = directory.path().join(relative);
        std::fs::create_dir_all(absolute.parent().expect("a parent directory"))
            .expect("the directory is created");
        std::fs::write(absolute, contents).expect("the file is written");
    }
    directory
}

/// Write `text` to `relative` in the workspace.
fn a_file_in(directory: &tempfile::TempDir, relative: &str, text: &str) {
    let absolute = directory.path().join(relative);
    std::fs::create_dir_all(absolute.parent().expect("a parent directory"))
        .expect("the directory is created");
    std::fs::write(absolute, text).expect("the file is written");
}

/// The resolved move of the workspace's test binary to the crate that defines what it exercises.
fn the_resolved_move_in(directory: &tempfile::TempDir) -> WorkspaceEdit {
    let overlay = Overlay::new();
    let workspace = Workspace {
        root: directory.path(),
        overlay: &overlay,
        fs: &tddy_fs_testing::DiskFs,
    };
    let moving = read_test_binary_move(&workspace, &a_move_of(MOVED_TEST, DESTINATION))
        .expect("the anchor is a test binary");

    resolve_test_binary_move(&workspace, &moving).expect("the move resolves")
}

/// What the workspace's move is refused with.
fn the_refused_move_in(directory: &tempfile::TempDir) -> String {
    let overlay = Overlay::new();
    let workspace = Workspace {
        root: directory.path(),
        overlay: &overlay,
        fs: &tddy_fs_testing::DiskFs,
    };
    let moving = read_test_binary_move(&workspace, &a_move_of(MOVED_TEST, DESTINATION))
        .expect("the anchor is a test binary");

    resolve_test_binary_move(&workspace, &moving)
        .expect_err("the move is refused")
        .to_string()
}

/// The moved test's own text with the resolved edits folded into it — what lands in the
/// destination's `tests/`.
fn the_moved_test_after_resolving(directory: &tempfile::TempDir) -> String {
    let overlay = Overlay::new();
    let workspace = Workspace {
        root: directory.path(),
        overlay: &overlay,
        fs: &tddy_fs_testing::DiskFs,
    };
    let edit = the_resolved_move_in(directory);
    let before = workspace.read(MOVED_TEST).expect("the moved test reads");

    tddy_code_restructuring::apply::edited(before, &edits_to(&edit, MOVED_TEST))
        .expect("the edits fold into the text they were measured against")
}

/// Every text edit a resolved move addresses to one file.
fn edits_to(edit: &WorkspaceEdit, path: &str) -> Vec<tddy_code_restructuring::TextEdit> {
    edit.changes
        .iter()
        .filter_map(|change| match change {
            FileEdit::Change {
                path: changed,
                edits,
            } if changed == path => Some(edits.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}
