# flat-t4 n42: the index daemon behind an interface, its extensions handed in (#flat-t4 42)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc`, `tddy-lsp-executor` and `tddy-tools` speak `code_index.CodeIndexService` through a new interface
  crate, `tddy-index-daemon-interface`. They no longer build the index daemon to compile its client.
- Whether a worktree has an index, and what operations a plan file lists, are asked through ports. `tddy-daemon` hands in
  what answers them.
- `tddy-index-daemon` no longer names `tddy-zed-extensions`. The programs load the installed extensions and hand them in.
- No behaviour changes: the same wire, refusals, log lines and served worktrees.

## Rows cut

| Row | From | To |
|---|---|---|
| P125 | `tddy-daemon-rpc` | `tddy-code-restructuring` |
| P139 | `tddy-daemon-rpc` | `tddy-index-daemon` |
| P201 | `tddy-index-daemon` | `tddy-zed-extensions` |
| P207 | `tddy-lsp-executor` | `tddy-index-daemon` |
| P375 | `tddy-tools` | `tddy-index-daemon` |

None of the node's rows is left out.

## Boundaries

- New edges: the three callers and `tddy-index-daemon` -> `tddy-index-daemon-interface`; `tddy-daemon-rpc` ->
  `tddy-code-restructuring/api`; the interface -> `tddy-rpc` (library) and `tddy-service-interface` (interface). Wiring:
  `tddy-daemon` -> `tddy-index-daemon` (a test dependency today), `tddy-zed-extensions` and `tddy-code-restructuring`;
  `tddy-index-daemon/whole` -> `tddy-zed-extensions`. No external crate is new.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Stay as they are: P197, P199 (`tddy-index-daemon` -> the engine and `tddy-lsp`), P410 (`tddy-zed-extensions` -> the
  engine), P372 (`tddy-tools` -> the engine), P67. They are nodes n19b and n20b.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; how `tddy-daemon` starts and supervises the index
  daemon (`src/index_daemon/`); the content of `code_index.proto`.
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-index-daemon-interface` | - | 80 / 20 |
| `tddy-index-daemon` | 3,838 / 6,399 | 3,770 / 5,250 |
| `tddy-index-daemon/whole/wiring-tests` | 0 / 228 | 0 / 1,370 |
| `tddy-code-restructuring` | 41,588 / 44,285 (over the limit) | 41,640 / 44,285 |
| `tddy-daemon-rpc` | 25,668 / 40,200 (over the limit) | 25,610 / 40,140 |
| `tddy-daemon` | 6,883 / 18,029 (over the limit) | 6,900 / 18,040 |
| `tddy-zed-extensions` | 3,501 / 1,968 | 3,560 / 1,968 |
| `tddy-lsp-executor` | 966 / 1,856 | 960 / 1,870 |
| `tddy-tools` | 7,164 / 7,778 | unchanged |

  Treatment of the three over the limit: none. They get a small port each, or lose lines.

## Placement

**Streak:** `#flat-t4`, node 42
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/index-daemon-api`
**Why standalone:** both needs of the node map (#1584, #1585) are on `master`.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1625 (n48, implemented) | `BUILD.bazel` of `tddy-daemon-rpc`, `tddy-daemon/src/runtime/mount_host.rs` (another block), root `BUILD.bazel`, `Cargo.lock` |
| #1620 (n52, draft; planned edits) | `BUILD.bazel` and `Cargo.toml` of `tddy-daemon-rpc` and `tddy-daemon`, root `BUILD.bazel`, `Cargo.lock` |
| #1628 (n33, draft; planned edits) | the same manifests, `tddy-daemon/src/runtime/mount_host.rs` (another block), `crates.json` |
| #1629 (n41, draft; planned edits) | the same manifests, `tddy-daemon/src/runtime/mount_host.rs` (another block) |
| n54b (`tddy-coder` RPC surface, being planned) | none expected beyond root `BUILD.bazel`, root `Cargo.toml` and `Cargo.lock` |

All are neighbouring lines, not the same change. None of them plans an edit in `code_navigation`, `code_session`,
`tddy-index-daemon`, `tddy-lsp-executor` or `tddy-zed-extensions`.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P125.json`, `P139.json`, `P201.json`, `P207.json` and `P375.json`, so `guard_test`
fails on exactly those five edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

Order: 1, 2 (P375), 3 (P207), 4 (P125, P139), 5 (P201), 6. Each step compiles by itself.

### 1. `packages/tddy-index-daemon-interface`

Class `interface`. It gets a row in `crates.json`, a line in `members` of the root `Cargo.toml`, and one in `_ON_BAZEL` of the
root `BUILD.bazel`. `build_script = True`, `build_deps = ["//packages/tddy-codegen"]`, `protoc = True`.

Moved from `tddy-index-daemon` unchanged: `build.rs`, `proto/code_index.proto`, the `proto` filegroup, and

```rust
pub mod proto {
    pub mod code_index { .. }        // messages, CodeIndexService, CodeIndexServiceServer, CodeIndexServiceTonicAdapter
    pub mod tonic_code_index { .. }  // the tonic client and server
}
pub const CODE_INDEX_SERVICE: &str = "code_index.CodeIndexService";
pub static CODE_INDEX_DESCRIPTOR_BYTES: &[u8] = ..;
pub type EventStream<T> = ReceiverStream<Result<T, tddy_rpc::Status>>;   // from src/service.rs
```

New, the port:

```rust
/// Which worktrees the host's code index serves.
pub trait IndexedWorkspaces: Send + Sync {
    /// Whether the index can serve `root`.
    fn serves(&self, root: &Path) -> bool;
}
```

The module names stay, so the `crate::proto::..` paths in `build.rs` hold. The test
`publishes_the_coordinate_its_schema_declares` and its helper `declared` move here from
`tests/code_index_service_acceptance.rs`, because they read the `.proto` beside the manifest.

`tddy-index-daemon` keeps `is_rust_workspace`, `serves_workspace`, `languages_served_at` and the two manifest-name constants, and
implements the port:

```rust
/// [`serves_workspace`] over one host's filesystem and languages.
pub struct HostIndexedWorkspaces { fs: Arc<dyn Fs>, supports: Option<Arc<SupportRegistry>> }
impl HostIndexedWorkspaces {
    pub fn rust_only(fs: Arc<dyn Fs>) -> Self;
    pub fn with_supports(fs: Arc<dyn Fs>, supports: Arc<SupportRegistry>) -> Self;
}
```

There is no re-export. These name the interface instead of `crate::proto` or `tddy_index_daemon::proto`: 13 files of
`tddy-index-daemon/src`, and the 20 files of its `tests/`, `whole/src` and `whole/wiring-tests` that use the messages. The
re-export `pub use tddy_code_restructuring::SupportRegistry` goes.

### 2. `tddy-tools` (P375)

`src/index_client.rs` and `src/index_console.rs` use only `proto::code_index` messages and `CodeIndexServiceClient`. Paths only.

### 3. `tddy-lsp-executor` (P207)

| File | Uses | Becomes |
|---|---|---|
| `src/index_backed.rs` | messages, client | interface |
| `src/index_backed.rs` | `SupportRegistry`, `serves_workspace` | `Arc<dyn IndexedWorkspaces>` |
| `src/restructure_via_index.rs` | messages, client | interface |
| `tests/lsp_tools_via_index.rs`, `tests/restructure_tools_via_index.rs` | messages, `CodeIndexService`, the tonic adapter and server, `EventStream` | interface |

```rust
impl IndexLspExecutor {
    pub fn new(index: Arc<dyn IndexChannel>, workspaces: Arc<dyn IndexedWorkspaces>, fs: Arc<dyn Fs>) -> Self;
}
/// The warm index a host manages, and the worktrees it serves.
pub struct ManagedIndex { pub channel: Arc<dyn IndexChannel>, pub workspaces: Arc<dyn IndexedWorkspaces> }
pub fn select_lsp_executor(fs: Arc<dyn Fs>, index: Option<ManagedIndex>, existing: Arc<dyn LspExecutor>) -> Arc<dyn LspExecutor>;
```

- `with_supports` goes: which worktrees are served is the port's answer, and it is required.
- `lsp_tools_via_index` never asks `is_available` of the index-backed executor, so its double panics when asked.
- `whole/wiring-tests/tests/index_availability_acceptance.rs` builds `HostIndexedWorkspaces::with_supports` over the same registry,
  and its package gains `tddy-index-daemon`.

### 4. `tddy-daemon-rpc` (P125, P139)

**`tddy-code-restructuring/api`, new** (`has_api = True`, a line in the root `BUILD.bazel`), with one submodule:

```rust
/// One operation of a plan file, as the plan spells it. Text a plan leaves out is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedOperation { pub id: String, pub kind: String, pub item: String, pub file: String, pub group: String }

#[derive(Debug, thiserror::Error)]
pub enum PlanListingError {
    #[error("not a restructure plan: {0}")]
    NotAPlan(String),
    #[error("an operation kind has no name")]
    UnnamedKind,
}

/// Lists the operations of a plan file's text, in plan order, with the ids the plan store gives those that have none.
pub trait PlanListing: Send + Sync {
    fn operations(&self, jsonl: &str) -> Result<Vec<PlannedOperation>, PlanListingError>;
}
```

`tddy-code-restructuring/src/plan_listing.rs` implements it on a unit struct `JsonlPlanListing`: `Plan::parse`,
`assign_missing_op_ids`, and `plan_row` and `anchor_item` as they stand in `code_navigation/plan.rs` today.

| File in `src/` | Uses | Becomes |
|---|---|---|
| `code_navigation/plan.rs` | `Anchor`, `Plan`, `RefactorOp` | the `PlanListing` port, in `read_plan_rows`; `PlanRow` is `PlannedOperation` |
| `code_navigation/plan.rs`, `convert.rs`, `index_channel.rs`, `position_query.rs`; `code_navigation.rs`; `code_session.rs`, `code_session/ask.rs`, `code_session/keep_alive.rs` | messages, client | interface |
| `code_navigation.rs` | `host_supports`, `pub use SupportRegistry` | leave; `tddy-daemon` calls step 5's function |
| `code_navigation/index_channel.rs` (`has_an_index`), `code_navigation.rs`, `code_session.rs` | `serves_workspace`, `SupportRegistry` | `IndexedWorkspaces::serves` |
| `code_navigation.rs`, `mod tests` | `LanguageSupport`, `ServerHandle`, `LanguageBackend`, `SupportRegistry` | the test moves, see below |

No file in `tests/` or `whole/wiring-tests` names either crate.

- The two refusals keep their codes and words: `NotAPlan` is `FAILED_PRECONDITION`, `UnnamedKind` is `INTERNAL`.
- `CodeNavigationServiceImpl::new(fs, git, worktrees, index_daemon, workspaces, plans)` takes both ports, six arguments.
  `with_supports` goes. `code_session::start` takes the port in place of `fs` and `supports`.
- `an_extension_only_worktree_whose_language_has_a_server_is_not_reported_none` tests the predicate, not the RPC. It moves to the
  unit tests of `tddy-index-daemon/src/lib.rs`, over `HostIndexedWorkspaces`, where the same stand-in support exists.
  `tddy-lsp/api` then leaves `dev_deps`.
- Four suites of `tddy-daemon` build the service without supports: `code_index_watch`, `code_session`, `code_navigation` and
  `plan_dialog` (`*_acceptance.rs`). They pass `HostIndexedWorkspaces::rust_only` and `JsonlPlanListing`. They and
  `tests/support/mod.rs` name the interface for messages and `EventStream`.

### 5. `tddy-index-daemon` (P201)

| Item today | Becomes |
|---|---|
| `host_supports`, `host_supports_launching`, `host_languages_launching`, `HostLanguages` (`src/lib.rs`) | move to `tddy-zed-extensions/src/host.rs`, unchanged, log target included. That crate has `InstalledExtensions` for `SupportRegistry` already |
| `WorkspaceIndex.verified_languages: Arc<Vec<ExtensionSupport>>`, `with_verified_languages` (`src/index.rs`, `src/service.rs`) | `Option<Arc<dyn VerifiedLanguages>>`; `None` is today's empty list: Rust only |
| `ExtensionVerify::for_languages(&languages, &servers)` (`src/queries/verify.rs`) | `languages.verifies_over(&servers)` |

The port stands beside `SourceVerify` in `tddy-code-restructuring/src/verify/source.rs`:

```rust
/// The installed languages a verify judges beyond Rust.
pub trait VerifiedLanguages: Send + Sync {
    fn supports(&self) -> Vec<&dyn LanguageSupport>;
    /// One verify per language, each over the server `servers` holds for it.
    fn verifies_over(&self, servers: &[(LanguageId, Arc<dyn DocumentDiagnostics>)]) -> Vec<Arc<dyn SourceVerify>>;
}
```

`tddy-zed-extensions/src/verify.rs` implements it on `VerifiedExtensions(Vec<ExtensionSupport>)`, through `for_languages`, which stays
for `tddy-tools-cli`. An empty list still returns before the changed files are read.

Four suites use the real extensions and move to `tddy-index-daemon/whole/wiring-tests/tests/`, 13 tests:

| Suite | Tests | Edit beside paths |
|---|---|---|
| `extension_anchors.rs` | 1 | fixture path |
| `extension_references.rs` | 3 | fixture path |
| `extension_verify.rs` | 2 | hands over `VerifiedExtensions` |
| `language_servers_on_first_use_acceptance.rs` | 7 | fixture path |

- The fixture path becomes `../../../tddy-zed-extensions/tests/fixtures`. `tests/no_analysis/mod.rs` stays and is compiled in by
  `#[path]` with `test_compile_data`, as `tddy-work-queue/whole/wiring-tests` does.
- The part gains `tddy-zed-extensions`, `tddy-code-analysis/api`, `tddy-task/contract`, the interface, `pretty_assertions`,
  `serde_json`, and `test_data` with the extension fixtures. `tddy-index-daemon` loses that `test_data`.
- `extension_readiness.rs` names no extension crate and stays.

### 6. Wiring, manifests, documents

- `tddy-index-daemon/whole/src/main.rs`: `installed_languages` calls `tddy_zed_extensions::host_languages_launching`; `wired` hands
  over `VerifiedExtensions`.
- `tddy-daemon/src/runtime.rs`: `tddy_zed_extensions::host_supports` at the same place, so a failure still stops the start. The
  context field `index_supports` becomes `indexed_workspaces: Arc<dyn IndexedWorkspaces>` (`runtime/build_context.rs`).
- `runtime/mount_entries.rs`: the two ports into `CodeNavigationServiceImpl::new`.
- `runtime/mount_host.rs`: `ManagedIndex` with `HostIndexedWorkspaces::rust_only`, which is what the executor answers today.
- `bazel/acceptance/flat-deps-fs-agent-backend-crates.txt`: the labels of the four suites, the build-script label, and the
  interface's targets.
- `docs/dev/guides/flat-dependencies.md` § _Interfaces_ says of interface crates that none exists; correct it.
- `Cargo.toml` of each package follows its `BUILD.bazel`; `tddy-daemon-rpc` keeps `tddy-code-restructuring`, because an api has no
  Cargo package. `Cargo.lock`.

### 7. Checks for `/green`

- `//tools/flat-dependencies:all`.
- Units and suites of `tddy-index-daemon` (with both `whole` parts), `tddy-lsp-executor` (with its wiring part) and
  `tddy-zed-extensions`; the units of `tddy-daemon-rpc` and `tddy-tools`; the five suites of `tddy-daemon` named above and
  `index_daemon_lifecycle_acceptance`; `index_daemon_client_acceptance` of `tddy-tools-cli`; the api's units.
- By reading: the binary and `tddy-daemon` still build their registries by the same function.

## Decisions

- **The fork: an interface crate, not a contract part.** The node map wanted `proto/` as a contract, as `tddy-build/proto`.
  The generated tonic adapter calls `tddy_service_interface::to_tonic_status`, and a contract may not depend on an interface;
  no row can permit it. Suites of two callers use that adapter. An `:api` cannot own a build script. The guide's second form,
  `tddy-<module>-interface`, allows both.
- Rejected: `code_index.proto` in `tddy-service-interface`, since every change of the index protocol would rebuild all its
  dependents. Rejected: a second home for the status conversion, since it changes the generator for every service.
- **`IndexedWorkspaces` is a port, not a moved function.** The answer walks the tree and reads the engine's registry, so it
  is no api value.
- **The port is required in both callers.** Today no registry means Rust only. That choice is now made by name in the wiring,
  with `rust_only`.
- **A `PlanListing` port, not a library part for the plan.** `Plan` has its codec, the engine's error type and snapshot hashing
  through the filesystem, over 1,200 lines. The caller needs five strings of each operation.
- **The host's registry is built in `tddy-zed-extensions`.** Two programs need it, and that crate has both types already. Copies in
  the two programs could drift; its doc comment names that risk.
- **`VerifiedLanguages` stands beside `SourceVerify`, in the engine.** Its signature needs `LanguageSupport` and `SourceVerify`, which
  have no api. Both sides reach the engine by rows that stay (P197, P410); n20b moves it with the other two.
- **One PR, no split.** P139 needs step 5's function in the wiring, and all steps need step 1.
- **Existing gap, kept:** `tddy-daemon` never gave the `Lsp*` executor its languages, so those tools answer "no index" on an
  extension-only worktree that the code pane does serve. Handing over the shared `indexed_workspaces` would close it; that is
  a behaviour change and not this PR.
- **Contract self-review:** every use in the callers of the five rows, tests included, was listed by grep. Each has a line in
  steps 2 to 5 and is in the interface, behind a port, or moves. No row cascades. `guard_test` fails on
  exactly the five edges; the other tests of `//tools/flat-dependencies` pass. Nothing else was built.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P125.json`, `P139.json`, `P201.json`, `P207.json` and `P375.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
