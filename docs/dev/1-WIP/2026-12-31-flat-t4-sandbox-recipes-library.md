# flat-t4 n47c: the sandbox recipes are a library (#flat-t4 47c)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-sandbox-recipes` becomes what its code nearly is: a library that turns declared tools and a recipe into a jail plan. The
  three things that make it a deep module leave it: two interface edges and one call of a program.
- `tddy-daemon-sandbox` keeps calling it, by the same functions. No session host gets an argument.
- No behaviour changes: every plan has the same reads, links, secrets, environment and policy.

## Rows cut

| Row | From | To |
|---|---|---|
| P160 | `tddy-daemon-sandbox` | `tddy-sandbox-recipes` |

The row leaves by a correction of the class, after the code has changed, as `P584` left when `tddy-graph` became a contract.
The guide's _Corrections_ section names it.

## How large it is

By grep on `4f11eb921`:

- About 21 Rust files change: 4 in `tddy-sandbox/contract` (3 of them moved whole), 1 in `tddy-sandbox/api`, 4 sources and 6
  suites of the recipes, 6 in `tddy-daemon-sandbox`.
- The entry points of `tddy-daemon-sandbox` that reach the recipes are `lower_tool_jail`, `build_tool_jail_plan`,
  `build_sandbox_plan`, `build_workspace_tool_plan`, `build_action_sandbox_plan`, `build_action_runner_plan` and
  `DaemonActionSandbox`. **No signature changes**, so none of their callers in `tddy-agent-launch`, `tddy-sandbox-app` or the
  suites does.
- About 145 files build a session host with `DaemonSessionHost::new`. **None changes.**
- About 125 files name `tddy_sandbox_api` or `tddy_sandbox`. None changes, because the interface goes on re-exporting its
  contract.
- **A compile-only implementer can do it.** The one new piece of logic is a conversion of about ten lines, with one unit test.
  Locally: the recipes' own suites, that unit test and the guard. CI runs the jail suites.

## Boundaries

- Classes touched: `tddy-sandbox/contract` (contract); `tddy-sandbox/api` (interface); `tddy-sandbox-recipes` (deep module, then
  library); `tddy-daemon-sandbox` (deep module).
- Edges of `tddy-sandbox-recipes`: it loses `//packages/tddy-sandbox/api` and `//packages/tddy-agent-backend/api`; it gains
  `//packages/tddy-sandbox/contract:tddy-sandbox-contract` and `//packages/tddy-sandbox/rules:tddy-sandbox-rules`. What is left is
  libraries and contracts, and `tddy-fs-testing` for its tests.
- No other edge, no new package, no external crate new to a package, no new allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-sandbox/contract` | 129 / 0 | 650 / 0 |
| `tddy-sandbox:api` | 561 / 0 | 40 / 0 |
| `tddy-sandbox-recipes` | 567 / 907 | 535 / 905 |
| `tddy-daemon-sandbox` | 5,001 / 1,911 | 5,070 / 1,945 |

## Placement

**Streak:** `#flat-t4`, node 47c
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/sandbox-recipes-library`
**Why standalone:** its need, node 47b (#1662), is on `master`.

## Dependencies

It needs no open PR. Expected overlap:

| PR | Files |
|---|---|
| #1651 (n43, in progress) | `Cargo.lock` |
| #1660 (n34b, in progress) | `tools/flat-dependencies/crates.json`; `Cargo.lock`; `bazel/acceptance` only if a label changes, which is not planned |
| #1655 (n37b), #1661 (n34c), both planned | none expected |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P160.json` is deleted. `guard_test` was run and fails on exactly that edge.
- No stubs are pushed.

## Green wave

Any time. One lane.

## Plan

### 1. The plan values move to the contract

`builder.rs`, `network.rs` and `error.rs` move whole from `tddy-sandbox/api` to `tddy-sandbox/contract/src`. They name only `std`,
the contract and the rules, so three `use` paths change and no body does:

| File | Path in it | Becomes |
|---|---|---|
| `builder.rs` | `crate::api::error::SandboxError`, `crate::api::network::EgressPolicy` | `crate::error::…`, `crate::network::…` |
| `builder.rs` | `pub use tddy_sandbox_contract::{CopySpec, SecretSource, SecretSpec, SymlinkSpec}` | `pub use crate::{…}` |

`contract/src/lib.rs` declares the three modules. `api/mod.rs` replaces its three `pub mod` lines with
`pub use tddy_sandbox_contract::{builder, error, network};`, beside the `ports` it re-exports the same way today. Its list of names
stays, so `tddy_sandbox_api::api::SandboxPlan` and `tddy_sandbox_api::api::builder::MachPolicy` are the same paths and types.

The signatures the recipes use, unchanged:

```rust
pub fn new(project_root: impl Into<PathBuf>, scratch_dir: impl Into<PathBuf>, egress_dir: impl Into<PathBuf>, command: Vec<String>) -> SandboxBuilder;
pub fn build(self) -> Result<SandboxPlan, SandboxError>;          // SandboxBuilder
pub fn add_secret(&mut self, secret: SecretSpec);                 // SandboxPlan
pub fn new(host: impl Into<String>, port: u16) -> HostPattern;
```

### 2. The recipes take a route in the jail's own words

The recipes use three fields of `HarnessRoute`: `env`, `secret_env` and `files`. In `tddy-sandbox-recipes/src/plan.rs`:

```rust
/// What a jail is given of the provider route its agent runs on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JailRoute {
    /// Non-secret environment; it wins a clash with the jail's own.
    pub env: Vec<(String, String)>,
    /// Delivered out of band, never in the environment map or on argv.
    pub secrets: Vec<SecretSpec>,
    /// Written owner-only into the scratch.
    pub files: Vec<JailRouteFile>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JailRouteFile { pub name: String, pub contents: String }
```

| Item | Becomes |
|---|---|
| `RunnerPlanRequest::route: Option<HarnessRoute>` | `Option<JailRoute>` |
| `route_secrets(builder, route: &HarnessRoute) -> SandboxBuilder` | `route: &JailRoute`; it adds each `SecretSpec` as it is |
| `route_files::materialise_route_files(fs, scratch_dir, route: &HarnessRoute)` | `route: &JailRoute` |

`SecretSpec` redacts a literal value in `Debug`, as `RouteSecret` does.

In `tddy-daemon-sandbox/src/runner_spawn.rs`, `fn jail_route(route: HarnessRoute) -> JailRoute` converts, and
`build_sandbox_plan` calls it. `SandboxRunnerSpawn::route` stays a `HarnessRoute`. The two other builders of a `RunnerPlanRequest`
(`sandbox_plan_builder.rs`, `workspace_tool_sandbox.rs`) pass `None` and do not change.

### 3. The loader's view of a binary moves to the daemon's sandbox

`HostBinaryLibraries`, `linked_libraries` (which runs `otool -L`) and `nearest_canonical_ancestor` move from `tool_grants.rs` to a new
private module, `tddy-daemon-sandbox/src/host_binary_libraries.rs`, with the three lines of `push_unique` they use. The trait stays:

```rust
pub trait BinaryLibraries { fn loader_read_dirs(&self, binary: &Path) -> Vec<PathBuf>; }
pub struct HostBinaryLibraries(pub std::sync::Arc<dyn tddy_fs_contract::Fs>);
```

Its only users are `tool_jail.rs`, `build_action_sandbox.rs` and `workspace_tool_sandbox.rs`, each once.

### 4. Imports

- Recipes, `src/{plan,route_files,tool_grants}.rs`: `tddy_sandbox_api::api::…` becomes `tddy_sandbox_contract::…`, or
  `tddy_sandbox_rules::…` for `system_baseline_reads`, `ReadReason` and `ReadSpec`. `ExecReadProbe` is
  `tddy_sandbox_contract::ports::ExecReadProbe`. `lib.rs` exports `JailRoute` and `JailRouteFile`, and no longer
  `HostBinaryLibraries`.
- Recipes, `tests/`: the same in `lower_jail_sections_unit`, `lower_mirror_over_a_seeded_home_unit`, `lower_network_unit`,
  `tool_grants_unit`, `route_files`, `route_secrets`. The last two build a `JailRoute` where they build a `HarnessRoute`; their
  assertions do not change.

### 5. The new test

In `runner_spawn.rs`, `#[cfg(test)] mod tests` at the end of the file: a routed spawn's plan carries the route's plain
environment, its secret by reference alone, and its file in the scratch. It uses `tddy_sandbox_testing::a_sandbox_ports()` and a
temporary directory, as the tests of `sandbox_plan_builder.rs` do.

### 6. Manifests and docs

- `BUILD.bazel` and `Cargo.toml` of the recipes; `Cargo.lock`.
- `crates.json`: `tddy-sandbox-recipes` becomes `library`, with a note that says what it does with the filesystem port; the note of
  `tddy-sandbox-contract` names the plan values.
- `docs/dev/guides/flat-dependencies.md` § _Corrections_: `tddy-sandbox-recipes`, deep module to library, and the row.
- `packages/tddy-daemon-sandbox/docs/architecture.md`: _Still open_ goes. `packages/tddy-sandbox/contract/README.md`: the values.
- New paths of `builder.rs`: `packages/tddy-sandbox/docs/code-issues/oversized-file-builder.md`, `docs/ft/coder/sandbox-builder.md`,
  `docs/dev/todo/2026-11-03-cgroups-has-no-context-dir-carve-out.md`.
- For `/green`: `//tools/flat-dependencies:all`, `//packages/tddy-sandbox-recipes:all`, `//packages/tddy-sandbox/contract:all`,
  `//packages/tddy-sandbox/api:all` and the unit target of `tddy-daemon-sandbox`; its other test targets built.

## Decisions

- **The second candidate of node 47b, in a smaller form.** Its plan put the route values in a contract of
  `tddy-agent-backend` and the `otool` call behind `SandboxPorts`. The code needs neither:
  - Only one function hands the recipes a route. A value of their own costs one conversion, saves a new package, and leaves
    the recipes with no word of model providers.
  - `HostBinaryLibraries` has three users, all in `tddy-daemon-sandbox`, which already runs `otool -L` in `runner_paths.rs`. A
    field on `SandboxPorts` would change each fixture that builds one.
- **Not the first candidate**, a `SandboxRecipes` port: about nine methods, and a double or an installed implementation for each
  suite that plans a jail.
- **The class is corrected after the code, not instead of it.** What is left takes the filesystem and the host's environment
  through ports, keeps nothing between calls and depends on libraries and contracts. It writes files through the port, as
  `tddy-actions/tools` and `tddy-sandbox/rules` do. The risk: a strict reader can call the policy of a recipe a decision.
  It is a fixed table from a named shape to its allows; the caller chooses the shape.
- **Not a new package.** Moving the code to a library part of another crate gives the same graph with more churn.
- **The builder may live in a contract.** `build()` validates and assembles its own type, with no I/O. That is a method of the
  contract's own types.
- **The interface re-exports the contract's modules.** It does so today for `ports` and the copy, symlink and secret values. It is
  the form of this package, not a compatibility path.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file. `guard_test` then names the edge
  `tddy-daemon-sandbox` to `tddy-sandbox-recipes` and no other. A grep for `tddy_sandbox_recipes` in `tddy-daemon-sandbox` finds the five
  files of the plan and one doc comment, and only wiring packages name the crate besides. Not proven until `/green` compiles it:
  that `builder.rs` and `network.rs` need nothing of the interface crate.

## TODO

- [ ] The plan values in the contract; the interface re-exports them.
- [ ] `JailRoute`, its conversion and its test.
- [ ] `HostBinaryLibraries` in `tddy-daemon-sandbox`.
- [ ] The class, the correction and the docs; `lines.py` and the numbers here; guard green with P160 gone.
