//! A crate move carries the interfaces only a build file can declare: an `:api` has no manifest of its
//! own, so the origin's `Cargo.toml` never names it, and its `BUILD.bazel` does.

use tddy_fs_testing::{DiskFs, Fs};

use super::manifest_edits::position_of;
use super::{
    resolve, test_binary_resolution, DeclarationKind, ItemReferences, ModuleReferences, Reference,
};
use crate::edit::WorkspaceEdit;
use crate::overlay::Overlay;
use crate::plan::{Plan, RefactorKind};
use crate::registry::Workspace;
use crate::Result;

const HEADER: &str = r#"{"v":1,"snapshot":{}}"#;

const MOVING_PROMPT: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/destination","reexport":"none"}"#;
const MOVING_PROMPT_INTO_A_NEW_CRATE: &str = r#"{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"crates/origin/src/prompt.rs","path":"prompt"},"to":"crates/fresh","name":"fresh","reexport":"none"}"#;
const MOVING_THE_TEST: &str = r#"{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"crates/origin/tests/golden.rs","path":"golden"},"to":"crates/destination"}"#;

const ORIGIN_BUILD: &str = r#"load("//bazel:rust.bzl", "tddy_rust_crate")

tddy_rust_crate(
    name = "origin",
    has_api = True,
    deps = ["//crates/shared/api:api"],
    dev_deps = ["//crates/clock/api"],
)
"#;
const DESTINATION_BUILD: &str = r#"load("//bazel:rust.bzl", "tddy_rust_crate")

tddy_rust_crate(
    name = "destination",
)
"#;
const DESTINATION_MANIFEST: &str = "[package]\nname = \"destination\"\n\n[dependencies]\n";

/// What a language server would answer: the references to the moving file's items a test states.
struct StatedReferences(Vec<ItemReferences>);

impl ModuleReferences for StatedReferences {
    fn outside_references(
        &mut self,
        _workspace: &Workspace<'_>,
        _file: &str,
    ) -> Result<Vec<ItemReferences>> {
        Ok(self.0.clone())
    }
}

pub(super) struct AWorkspace {
    directory: tempfile::TempDir,
    overlay: Overlay,
    references: Vec<ItemReferences>,
}

/// A Bazel workspace of `origin`, which has an interface of its own and depends on those of `shared`
/// and, for its tests, `clock`; and of `destination`, which depends on nothing. No manifest names an
/// interface.
pub(super) fn a_workspace_with_interfaces() -> AWorkspace {
    AWorkspace {
        directory: tempfile::tempdir().expect("a temporary directory"),
        overlay: Overlay::new(),
        references: Vec::new(),
    }
    .with("MODULE.bazel", "")
    .with(
        "Cargo.toml",
        "[workspace]\nmembers = [\n    \"crates/origin\",\n    \"crates/destination\",\n]\n",
    )
    .with(
        "crates/origin/Cargo.toml",
        "[package]\nname = \"origin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    )
    .with("crates/origin/BUILD.bazel", ORIGIN_BUILD)
    .with(
        "crates/origin/src/lib.rs",
        "pub use origin_api::api;\n\npub mod prompt;\n",
    )
    .with_the_interface_of("origin")
    .with_the_interface_of("shared")
    .with_the_interface_of("clock")
    .with("crates/destination/Cargo.toml", DESTINATION_MANIFEST)
    .with("crates/destination/BUILD.bazel", DESTINATION_BUILD)
    .with("crates/destination/src/lib.rs", "")
}

impl AWorkspace {
    pub(super) fn with(self, relative: &str, text: &str) -> Self {
        let absolute = self.directory.path().join(relative);
        DiskFs
            .create_dir_all(absolute.parent().expect("a parent"))
            .expect("directories");
        DiskFs
            .write_atomic(&absolute, text.as_bytes(), None)
            .expect("the file is written");
        self
    }

    fn with_the_interface_of(self, package: &str) -> Self {
        self.with(
            &format!("crates/{package}/api/BUILD.bazel"),
            &format!(
                "load(\"//bazel:rust.bzl\", \"tddy_rust_api\")\n\ntddy_rust_api(\n    \
                 crate_name = \"{package}\",\n)\n"
            ),
        )
    }

    pub(super) fn whose_moving_module_reads(self, text: &str) -> Self {
        self.with("crates/origin/src/prompt.rs", text)
    }

    fn whose_moving_test_reads(self, text: &str) -> Self {
        self.with("crates/origin/tests/golden.rs", text)
    }

    /// The crate file `caller`, reading `text`, which names `item` of the moving module.
    pub(super) fn whose_item_is_named_in(self, item: &str, caller: &str, text: &str) -> Self {
        self.whose_item_of_is_named_in("crates/origin/src/prompt.rs", item, caller, text)
    }

    /// The crate file `caller`, reading `text`, which names `item` of the moving module `module`.
    pub(super) fn whose_item_of_is_named_in(
        mut self,
        module: &str,
        item: &str,
        caller: &str,
        text: &str,
    ) -> Self {
        let module = self.workspace().read(module);
        let module = module.expect("the moving module is written first");
        let declared = module.find(item).expect("the module declares the item");
        self.references.push(ItemReferences {
            item: item.to_string(),
            referenced_at: text
                .match_indices(item)
                .map(|(at, _)| Reference {
                    path: caller.to_string(),
                    at: position_of(text, at),
                })
                .collect(),
            declared_at: position_of(&module, declared),
            within: Vec::new(),
            kind: DeclarationKind::Item,
        });
        self.with(caller, text)
    }

    pub(super) fn workspace(&self) -> Workspace<'_> {
        Workspace {
            root: self.directory.path(),
            overlay: &self.overlay,
            fs: &DiskFs,
        }
    }

    /// The edit the plan line `line` resolves to here, or its refusal.
    pub(super) fn resolving(&self, line: &str) -> std::result::Result<WorkspaceEdit, String> {
        let plan = Plan::parse(&format!("{HEADER}\n{line}\n")).expect("the plan parses");
        let (workspace, op) = (self.workspace(), &plan.ops[0]);
        let references = &mut StatedReferences(self.references.clone());
        let edit = if line == MOVING_THE_TEST {
            super::read_test_binary_move(&workspace, op)
                .and_then(|moving| test_binary_resolution(&workspace, &moving))
                .map(|resolution| resolution.edit)
        } else if op.op == RefactorKind::MoveClusterToCrate {
            super::cluster::named_by(&workspace, op)
                .and_then(|cluster| super::cluster_resolution(references, &workspace, &cluster))
                .map(|resolution| resolution.edit)
        } else {
            resolve(references, &workspace, op)
        };
        edit.map_err(|refusal| refusal.to_string())
    }

    /// What `check` says against the plan line `line` from the files alone.
    pub(super) fn unrunnable(&self, line: &str) -> String {
        let plan = Plan::parse(&format!("{HEADER}\n{line}\n")).expect("the plan parses");
        super::unrunnable_moves(&self.workspace(), &plan.ops)
            .expect("the files are readable")
            .join("\n")
    }

    /// What `path` reads as once the move `line` describes is made.
    pub(super) fn reading_after(&self, line: &str, path: &str) -> String {
        let edit = self.resolving(line).expect("the move resolves");
        let mut overlay = self.overlay.clone();
        let fs = &DiskFs;
        overlay
            .record(fs, self.directory.path(), &edit)
            .expect("the edit folds into the overlay");
        let moved = Workspace {
            root: self.directory.path(),
            overlay: &overlay,
            fs,
        };
        moved.read(path).expect("the file is there after the move")
    }
}

/// [`DESTINATION_BUILD`] with `attribute` listing `labels`.
fn the_destination_listing(attribute: &str, labels: &[&str]) -> String {
    let labels: String = labels
        .iter()
        .map(|label| format!("        \"{label}\",\n"))
        .collect();
    DESTINATION_BUILD.replace(
        "    name = \"destination\",\n",
        &format!("    name = \"destination\",\n    {attribute} = [\n{labels}    ],\n"),
    )
}

#[test]
fn carries_the_origin_s_own_interface() {
    // Given a module that reaches its crate's interface through the crate's re-export
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("use crate::api::home::Home;\n\npub fn of(_: Home) {}\n");

    // Then it names the interface's own crate, which the destination's build file lists
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/src/prompt.rs"),
        "use origin_api::api::home::Home;\n\npub fn of(_: Home) {}\n"
    );
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        the_destination_listing("deps", &["//crates/origin/api"])
    );
}

#[test]
fn leaves_the_destination_s_manifest_alone() {
    // Given a module that names an interface and no crate with a manifest
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("use shared_api::api::Clock;\n\npub fn of(_: Clock) {}\n");

    // Then there is nothing to say in a manifest
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/Cargo.toml"),
        DESTINATION_MANIFEST
    );
}

#[test]
fn carries_an_interface_only_a_body_names() {
    // Given a module with no `use` of the interface it calls
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("pub fn now() -> u64 {\n    shared_api::api::now()\n}\n");

    // Then it is carried all the same, in the origin's spelling of its label
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        the_destination_listing("deps", &["//crates/shared/api:api"])
    );
}

#[test]
fn carries_an_interface_only_tests_name_as_a_dev_dependency() {
    // Given a module whose tests alone name an interface
    let workspace = a_workspace_with_interfaces().whose_moving_module_reads(
        "pub fn two() -> u64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    use \
         clock_api::api::Tick;\n\n    fn of(_: Tick) {}\n}\n",
    );

    // Then the destination's tests get it
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        the_destination_listing("dev_deps", &["//crates/clock/api"])
    );
}

#[test]
fn does_not_list_an_interface_the_destination_already_has() {
    // Given a destination that lists the interface, in the other spelling of its label
    let listing = the_destination_listing("deps", &["//crates/shared/api"]);
    let workspace = a_workspace_with_interfaces()
        .with("crates/destination/BUILD.bazel", &listing)
        .whose_moving_module_reads("use shared_api::api::Clock;\n\npub fn of(_: Clock) {}\n");

    // Then its build file stays as it is
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        listing
    );
}

#[test]
fn does_not_list_the_destination_s_own_interface() {
    // Given a module that names the interface of the crate it moves to, which the rule adds itself
    let with_an_interface = DESTINATION_BUILD.replace(
        "    name = \"destination\",\n",
        "    name = \"destination\",\n    has_api = True,\n",
    );
    let workspace = a_workspace_with_interfaces()
        .with_the_interface_of("destination")
        .with("crates/destination/BUILD.bazel", &with_an_interface)
        .with(
            "crates/origin/BUILD.bazel",
            &ORIGIN_BUILD.replace("//crates/shared/api:api", "//crates/destination/api"),
        )
        .whose_moving_module_reads("use destination_api::api::Seat;\n\npub fn of(_: Seat) {}\n");

    // Then the build file, where a second mention is an error, stays as it is
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        with_an_interface
    );
}

#[test]
fn a_crate_the_move_creates_lists_the_interface() {
    // Given a move into a crate that is not there yet
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("use shared_api::api::Clock;\n\npub fn of(_: Clock) {}\n");

    // Then its new build file lists what the module names
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT_INTO_A_NEW_CRATE, "crates/fresh/BUILD.bazel"),
        the_destination_listing("deps", &["//crates/shared/api:api"])
            .replace("\"destination\"", "\"fresh\"")
    );
}

#[test]
fn refuses_a_crate_neither_file_declares() {
    // Given a module naming a crate that no file of its package declares
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("use elsewhere_api::api::Clock;\n\npub fn of(_: Clock) {}\n");

    // When the move is resolved
    let refusal = workspace
        .resolving(MOVING_PROMPT)
        .expect_err("nothing says where the crate comes from");

    // Then both files are named
    assert!(
        refusal.contains(
            "names `elsewhere_api`, which neither crates/origin/Cargo.toml nor \
             crates/origin/BUILD.bazel declares"
        ),
        "{refusal}"
    );
}

#[test]
fn refuses_an_interface_only_tests_may_use_in_other_code() {
    // Given a module whose own code names what the origin lists for its tests alone
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("use clock_api::api::Tick;\n\npub fn of(_: Tick) {}\n");

    // Then the move is refused, as it is for a dev-dependency of a manifest
    let refusal = workspace
        .resolving(MOVING_PROMPT)
        .expect_err("the code does not build where it is");
    assert!(refusal.contains("names `clock_api`"), "{refusal}");
}

#[test]
fn a_moved_test_takes_the_interfaces_it_names_with_it() {
    // Given a test that imports one interface and names another in a body alone
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("")
        .whose_moving_test_reads(
            "use clock_api::api::Tick;\n\n#[test]\nfn ticks() {\n    let _: Tick = \
             shared_api::api::tick();\n}\n",
        );

    // Then the destination's tests get both
    assert_eq!(
        workspace.reading_after(MOVING_THE_TEST, "crates/destination/BUILD.bazel"),
        the_destination_listing(
            "dev_deps",
            &["//crates/clock/api", "//crates/shared/api:api"]
        )
    );
}

#[test]
fn refuses_a_moved_test_naming_a_crate_neither_file_declares() {
    // Given a test importing a crate that no file of its package declares
    let workspace = a_workspace_with_interfaces()
        .whose_moving_module_reads("")
        .whose_moving_test_reads("use elsewhere_api::api::Tick;\n\nfn of(_: Tick) {}\n");

    // When the move is resolved
    let refusal = workspace
        .resolving(MOVING_THE_TEST)
        .expect_err("nothing says where the crate comes from");

    // Then both files are named
    assert!(
        refusal.contains(
            "names `elsewhere_api`, which neither crates/origin/Cargo.toml nor \
             crates/origin/BUILD.bazel declares"
        ),
        "{refusal}"
    );
}

/// [`a_workspace_with_interfaces`], where `origin` passes on a module of `roster`, which passes it on
/// from its own interface. Only `roster` declares that interface.
fn a_workspace_forwarding_an_interface() -> AWorkspace {
    a_workspace_with_interfaces()
        .with(
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nroster = { path = \"../roster\" }\n",
        )
        .with(
            "crates/origin/src/lib.rs",
            "pub use roster::routing;\n\npub mod prompt;\n",
        )
        .with(
            "crates/roster/Cargo.toml",
            "[package]\nname = \"roster\"\n\n[dependencies]\n",
        )
        .with(
            "crates/roster/BUILD.bazel",
            "tddy_rust_crate(\n    name = \"roster\",\n    has_api = True,\n)\n",
        )
        .with(
            "crates/roster/src/lib.rs",
            "pub use roster_api::api::{routing, seats};\n",
        )
        .with_the_interface_of("roster")
}

#[test]
fn carries_an_interface_another_crate_passes_on() {
    // Given a module that reaches an interface through two re-exports
    let workspace = a_workspace_forwarding_an_interface()
        .whose_moving_module_reads("use crate::routing::Route;\n\npub fn of(_: Route) {}\n");

    // Then it names the interface itself, which the destination's build file lists
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/src/prompt.rs"),
        "use roster_api::api::routing::Route;\n\npub fn of(_: Route) {}\n"
    );
    assert_eq!(
        workspace.reading_after(MOVING_PROMPT, "crates/destination/BUILD.bazel"),
        the_destination_listing("deps", &["//crates/roster/api"])
    );
}

#[test]
fn a_moved_test_names_the_interface_another_crate_passes_on() {
    // Given a test that reaches an interface through its crate, in a group and in a body
    let workspace = a_workspace_forwarding_an_interface()
        .whose_moving_module_reads("")
        .whose_moving_test_reads(
            "use origin::routing::{Route, Seat};\n\n#[test]\nfn routes() {\n    let _: Route = \
             origin::routing::first(Seat);\n}\n",
        );

    // Then each path goes through the interface's own modules, and its label is listed
    assert_eq!(
        workspace.reading_after(MOVING_THE_TEST, "crates/destination/tests/golden.rs"),
        "use roster_api::api::routing::{Route, Seat};\n\n#[test]\nfn routes() {\n    let _: Route = \
         roster_api::api::routing::first(Seat);\n}\n"
    );
    assert_eq!(
        workspace.reading_after(MOVING_THE_TEST, "crates/destination/BUILD.bazel"),
        the_destination_listing("dev_deps", &["//crates/roster/api"])
    );
}

#[test]
fn says_which_file_lacks_a_crate_only_the_build_file_lists() {
    // Given a module naming a crate with a manifest, which the origin lists for Bazel alone
    let workspace = a_workspace_with_interfaces()
        .with(
            "crates/origin/BUILD.bazel",
            &ORIGIN_BUILD.replace("//crates/shared/api:api", "//crates/wall-clock"),
        )
        .with(
            "crates/wall-clock/Cargo.toml",
            "[package]\nname = \"wall-clock\"\n",
        )
        .whose_moving_module_reads("use wall_clock::Tick;\n\npub fn of(_: Tick) {}\n");

    // When the move is resolved
    let refusal = workspace
        .resolving(MOVING_PROMPT)
        .expect_err("a manifest has to declare a crate that has one");

    // Then the file to correct is named, and the label that is already right
    assert!(
        refusal.contains(
            "names `wall_clock`, which crates/origin/BUILD.bazel lists as `//crates/wall-clock` but \
             crates/origin/Cargo.toml does not declare"
        ),
        "{refusal}"
    );
}
