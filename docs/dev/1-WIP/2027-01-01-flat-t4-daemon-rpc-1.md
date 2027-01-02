# flat-t4 n83: the daemon's RPC handlers off the app debug tools and discovery (#flat-t4 83)

**Type**: Refactor
**Complexity**: 3/5 (P123: 3, P133: 2)
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc` is given the app debug tools through a port in `tddy-app-debug/api`, and no longer names the crate that implements them.
- The `catalog.CatalogService` adapter moves from `tddy-discovery` to `tddy-daemon-rpc`, the only crate that implements its handler.
- The other names `tddy-daemon-rpc` takes from `tddy-discovery` are read from `tddy-discovery/api`, where they already are.
- What a session is offered, what a call answers, every refusal and every audit record stay as they are.

## Rows cut

| Row | From | To |
|---|---|---|
| P123 | `tddy-daemon-rpc` | `tddy-app-debug` |
| P133 | `tddy-daemon-rpc` | `tddy-discovery` |

P131 and P143, the other two rows of n83, are already cut.

## What was verified on `78b400d13`

### n61 is not needed

The map makes n83 wait for n61. The part of n61 that this node needs, the `ModelLoops` port, landed in #1666. Its open row, P374, is
`tddy-tools` → `tddy-discovery` over `subagent_runtime`; `tddy-daemon-rpc` names nothing of `subagent_runtime` in its sources, tests or parts.

### Uses of `tddy-app-debug`

| File | Uses | Treatment |
|---|---|---|
| `src/exec_tool.rs`, `src/families.rs` | `Arc<AppDebug>` in the slot and in `attach_app_debug` | `Arc<dyn AppDebugTools>` |
| `src/exec_tool/app_debug.rs` | `gate().{offers, decide, finish, windows_for}`, `pump().send`, `Admitted`, `AuditOutcome`, `Outgoing`, `ToolCall`, `WindowInfo` | the port and its values |
| `src/exec_tool/project_home.rs` | `gate().offers` through the slot | `offers` of the port |
| `src/exec_tool/app_debug_eval.rs` | `run_eval`, `sessions().session(..).name`, `EvalCall`, `Admitted` | the port and its values |
| `tests/app_debug_{gate,logs,eval,inspect}_acceptance.rs` | the real `AppDebug`, its sources, its audit trail and its service | go to `whole/wiring-tests` |
| `whole/worktree-tests` (manifests only) | no suite names it | the dependency line goes, in both manifests |

`src/exec_tool/app_debug_inspect.rs` names it in a comment only.

### Uses of `tddy-discovery`

| File | Uses | Treatment |
|---|---|---|
| `src/families.rs` | `CatalogServiceImpl`, `build_catalog_entry` | move here (§ 1) |
| `src/catalog/ports.rs`, `src/exec_tool/project_home_start_options.rs` | `CatalogHandler` | moves here (§ 1) |
| `src/catalog/agent_rows.rs` | `harness_profile_rows`, `load_harness_profiles_on` | `api::harness_profile`: the first as it is, the second as `DirectoryHarnessProfiles.profiles_in`, which is its whole body |
| `src/catalog/subagent_row.rs` | `SpecializedAgentDef`, `normalize_replaced_tools` | `api::agent_def`, `api::subagent` |
| `src/exec_tool/project_home/answer.rs` | `PermissionAnswer` | `api::subagent::permission` |
| `tests/rpc_handlers_acceptance.rs` | `CatalogServiceImpl` | this crate's own, after § 1 |
| `tests/session_agent_replacement_acceptance.rs` | `normalize_replaced_tools` | `api::subagent` |
| `tests/session_agent_conversation_acceptance.rs` | `SpecializedModelLoops`, the real turn loops | goes to `whole/wiring-tests` |

`whole/wiring-tests`, `whole/worktree-tests` and `whole/coding-agent-tests` keep their dependency on `tddy-discovery`: they are wiring parts. Eight more
suites that named it left the crate in #1670.

## Boundaries

- New: `packages/tddy-app-debug/api` (an interface; a Bazel target, not a Cargo package).
- Edges gained, all allowed: `tddy-daemon-rpc` → `tddy-app-debug/api`; `tddy-daemon-rpc` → `tddy-discovery/api` in `deps` (it is in `dev_deps`
  now); `tddy-app-debug/api` → `tddy-rpc` (library) and `tddy-service-interface` (interface); `whole/wiring-tests` → `tddy-app-debug`.
- No new crate, external crate, allowlist row or facade of the moved names.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-tool-engine`, `tddy-work-queue` and `src/work_queue/`.
- `tddy-daemon` and `tddy-desktop` go on naming both implementations: they are wiring.

### What this does for P126 and P128 (n84)

Neither row has an API need on this node. They meet in files only.

- **Prepares:** five suites that name `tddy_core` leave the crate's own tests. 33 files under `tests/` name it now; after this node, 28.
  The catalogue files name `tddy-discovery/api`, so n84 edits only the `tddy_core` and `tddy_coding_agent_specs` lines there.
- **Shared files:** `catalog/agent_rows.rs` (P126), `catalog/subagent_row.rs` and `exec_tool/project_home/answer.rs` (both rows),
  `exec_tool/project_home.rs` (both), `exec_tool/project_home_start_options.rs` (P126), and `BUILD.bazel`.
- **Does not complicate:** the two catalogue files that move in name neither crate. The bulk of P128, 81 source files that name `tddy_core`, is as it was.

## Placement

**Streak:** `#flat-t4`, node 83
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-rpc-1`

## Dependencies

None: both rows can be built now. #1670, which P133 waited for, is on master, and so is #1694.

Shared files with the PRs in flight:

| PR | Shared files |
|---|---|
| #1711 (n31b, P383) | `packages/tddy-daemon-rpc/BUILD.bazel` and `src/exec_tool/project_home_start_options.rs` (one `use` line each); `whole/worktree-tests/BUILD.bazel`; `Cargo.lock` |
| #1702, #1703 and #1705 (`#queue-truth`) | `packages/tddy-daemon-rpc/src/exec_tool.rs` and `src/families.rs`: they add fields and `attach_*` methods, and this node changes the type in three other lines |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/{P123,P133}.json` are deleted.
- [x] `//tools/flat-dependencies:all` with the rows gone: see `## Decisions`, contract self-review.
- No stubs are pushed.

## Green wave

One run, in the order of `### Hand moves`: M1 (P133), then M2 and § 3 (P123), then M3. M1 and M2 build on their own, so each is a commit.

## Plan

### 1. The catalogue adapter moves to `tddy-daemon-rpc` (P133)

`catalog_service.rs` (80 lines) and `catalog_entry.rs` (24 lines) move whole. Signatures do not change:

```rust
pub trait CatalogHandler: Send + Sync { /* list_tools, list_agents, list_agent_models, list_subagents */ }
pub struct CatalogServiceImpl<H> { /* host: Arc<H> */ }
impl<H> CatalogServiceImpl<H> { pub fn new(host: Arc<H>) -> Self; }
pub const CATALOG_SERVICE: &str = "catalog.CatalogService";
pub fn build_catalog_entry<S>(service: S) -> tddy_rpc::ServiceEntry where S: CatalogService + Send + Sync + 'static;
```

`tddy-daemon-rpc` declares both as `pub mod` and, as it does for `ProjectServiceImpl` and `WorkQueueServiceImpl`, names `CatalogServiceImpl` at its root.

No re-export stays in `tddy-discovery/src/lib.rs`: with one, `tddy-discovery` would depend on the crate that depends on it. The callers:

| Caller | Name |
|---|---|
| `tddy-daemon-rpc/src/families.rs` | `CatalogServiceImpl`, `build_catalog_entry` |
| `tddy-daemon-rpc/tests/rpc_handlers_acceptance.rs` | `CatalogServiceImpl` |
| `tddy-daemon/src/runtime/tasks.rs` (line 152) | `CatalogServiceImpl`, as `tddy_daemon_rpc::CatalogServiceImpl` |

The inline test `unbundle_catalog_entry_tests::names_the_service_family_a_moves_to` of `tddy-discovery/src/lib.rs` goes with its function.

Then the `api` paths of the second table above, by hand: no code moves.

### 2. `tddy-app-debug/api`

Four modules move there, and one is new.

| Module | Holds | From |
|---|---|---|
| `refusal` | `RefusalCode`, `Refusal`, `impl From<Refusal> for Status` | `refusal.rs`, whole |
| `admission` | `Principal`, `Caller`, `Grant`, `ToolCall`, `Admitted` | `caller.rs`, `grants.rs`, `gate.rs` |
| `audit_outcome` | `AuditOutcome` | `audit.rs` |
| `window` | `Target`, `PageDescription`, `WindowInfo`, `WindowAnswer`, `Outgoing`, `EvalCall` | `windows.rs`, `pump.rs`, `eval.rs` |
| `tools` | the port | new |

```rust
/// The app debug tools of one daemon, as the handler that serves their calls uses them.
#[async_trait]
pub trait AppDebugTools: Send + Sync {
    /// Whether the tools are offered to `session_id` for the holder of `session_token`. Not audited.
    async fn offers(&self, session_token: &str, session_id: &str) -> bool;
    /// Decide `call`, writing its `requested` record first and a `refused` one when it is not admitted.
    async fn decide(&self, call: &ToolCall) -> Result<Admitted, Refusal>;
    /// Record how an admitted call ended.
    fn finish(&self, admitted: &Admitted, outcome: AuditOutcome, result_json: &str) -> Result<(), Refusal>;
    /// The windows an admitted call may see.
    fn windows_for(&self, admitted: &Admitted) -> Vec<WindowInfo>;
    /// Ask an attached window and wait for its answer. Audits every refusal it makes itself.
    async fn ask(&self, outgoing: Outgoing) -> Result<WindowAnswer, Refusal>;
    /// The display name of the admitted call's session, when its caller holds the session.
    fn session_name(&self, admitted: &Admitted) -> Option<String>;
    /// Ask the operator, then run the script in the window: its settled value, or the script's own error.
    async fn run_eval(&self, admitted: &Admitted, call: EvalCall) -> Result<Result<String, String>, Refusal>;
}
```

New `packages/tddy-app-debug/src/tools.rs`: `impl AppDebugTools for AppDebug`, each method one call on `gate()`, `pump()`, `sessions()` or
`eval::run_eval`. What stays in `src/`: the gate, the pump, the stores, the sources, the audit log, the service and `AppDebug` itself.

`lib.rs` gets `pub use tddy_app_debug_api::api;` and loses the `pub use` of every moved name. Callers of those names, re-pointed to `tddy_app_debug::api::…`:
the crate's own modules and its seven test files, and `tddy-daemon/tests/app_debug_settings_acceptance.rs` (`AuditOutcome`, `Caller`, `Principal`).
`tddy-desktop` names `AppDebugNativeEvaluator`, which stays.

### 3. `tddy-daemon-rpc` is given the port (P123)

| Signature after | Callers |
|---|---|
| `ExecToolRpcHandler::attach_app_debug(&self, tools: Arc<dyn AppDebugTools>)` | `RpcHandlers::attach_app_debug` |
| `RpcHandlers::attach_app_debug(&self, tools: Arc<dyn AppDebugTools>)` | `tddy-daemon/src/runtime/mount_app_debug.rs`; five calls in the four suites |

Each call site passes `tools.clone()`: `Arc::clone(&tools)` does not coerce to the trait object. A daemon that attached none goes on refusing by name
(`attached_app_debug`); nothing stands in for it. `run_the_eval` keeps its fallback to the session id when the session has no name to show.

### 4. Suites

| Suite | Tests | Goes to |
|---|---|---|
| `app_debug_gate_acceptance` | 7 | `whole/wiring-tests` |
| `app_debug_logs_acceptance` | 2 | `whole/wiring-tests` |
| `app_debug_eval_acceptance` | 3 | `whole/wiring-tests` |
| `app_debug_inspect_acceptance` | 1 | `whole/wiring-tests` |
| `session_agent_conversation_acceptance` | 6 | `whole/wiring-tests` |

None of them has a support module. No assertion changes. Compare test names before and after, and show each moved suite in the Bazel output.

### 5. Manifests

- `tddy-daemon-rpc/BUILD.bazel`: `//packages/tddy-app-debug` and `//packages/tddy-discovery` become their `/api:api`; the `dev_deps` line of
  `tddy-discovery/api` goes, as `deps` holds it. `Cargo.toml` keeps its two lines, as the other cut rows do.
- `tddy-app-debug`: `has_api = True`, and `api/BUILD.bazel` with `async-trait`, `serde`, `tddy-rpc` and `tddy-service-interface`.
- Root `BUILD.bazel`: `tddy-app-debug/api` in `FLAT_DEPENDENCY_PACKAGES`.
- `whole/wiring-tests`: gains `tddy-app-debug` and `tokio-stream` in both manifests; `Cargo.lock` by `//:crates_repin`.
- `whole/worktree-tests`: loses `tddy-app-debug`.
- Docs at wrap: `tddy-discovery/docs/catalog-service.md` goes to `tddy-daemon-rpc/docs`; the architecture pages of both callers and of
  `tddy-app-debug`; the row of these two files in `docs/dev/todo/2026-10-08-drain-tddy-discovery-into-purpose-named-crates-and-remove-it.md`.

### Hand moves

`git mv` and the Edit and Write tools. Bodies, doc comments, derives and field order stay as they are; only paths change.

**M1. The catalogue adapter (P133), 9 files.**

1. `git mv packages/tddy-discovery/src/catalog_service.rs packages/tddy-daemon-rpc/src/catalog_service.rs`, and the same for `catalog_entry.rs`. Both
   import only `std`, `async_trait`, `tddy_rpc` and `tddy_service_interface`. Two comments change: the first line "served from this crate" stays
   true; "The implementation lives in `tddy-daemon`" in `catalog_entry.rs` does not.
2. `tddy-discovery/src/lib.rs`: delete `pub mod catalog_entry;`, `pub mod catalog_service;`, the two `pub use` lines and the module
   `unbundle_catalog_entry_tests`. Put that module at the end of `tddy-daemon-rpc/src/catalog_entry.rs`, with its name and its test's name unchanged.
3. `tddy-daemon-rpc/src/lib.rs`: `pub mod catalog_entry;`, `pub mod catalog_service;` and `pub use catalog_service::CatalogServiceImpl;`.
4. Callers: `src/families.rs`, `src/catalog/ports.rs` (the doc link too), `src/exec_tool/project_home_start_options.rs`,
   `tests/rpc_handlers_acceptance.rs`, and `tddy-daemon/src/runtime/tasks.rs`.

**M2. `tddy-app-debug/api` (P123), 27 files: over the 15-file mark.** Its shape, for the engine session: twelve items are gathered from seven modules of
one crate into three new modules of that crate's new `api/`, and an eighth module moves there whole; each item leaves siblings behind in its module that go on
naming it; the crate's modules, tests and one test of another crate are re-pointed. Nothing leaves the crate.

New, 8 files in `packages/tddy-app-debug/api/`:

| File | Content |
|---|---|
| `BUILD.bazel` | `tddy_rust_api`, as in `tddy-discovery/api`: `crate_name = "tddy_app_debug"`, `crates = ["serde"]`, `proc_macro_crates = ["async-trait"]`, `deps` on `tddy-rpc` and `tddy-service-interface` |
| `lib.rs`, `mod.rs` | the crate root with `#[path = "mod.rs"] pub mod api;`, and the five modules |
| `refusal.rs` | `git mv` of `src/refusal.rs` |
| `admission.rs` | `Principal`, `Caller` and its `impl` from `caller.rs`; `Grant` from `grants.rs`; `ToolCall`, `Admitted` from `gate.rs`. No imports |
| `audit_outcome.rs` | `AuditOutcome` and its `impl` from `audit.rs`. Imports `serde::{Deserialize, Serialize}` |
| `window.rs` | `Target` and its `impl`, `PageDescription`, `WindowInfo` from `windows.rs`; `WindowAnswer`, `Outgoing` from `pump.rs`; `EvalCall` from `eval.rs`. Imports `tddy_rpc::RequestTransport` and the proto's `answer_request_request` and `WindowRequest` |
| `tools.rs` | the port of § 2, new |

Edited in `packages/tddy-app-debug`, 18 files (`src/refusal.rs` is counted above):

| File | Change |
|---|---|
| `src/lib.rs` | § 2; `mod refusal` goes, `mod tools` comes; `caller`, `grants` and `gate` stay |
| `src/tools.rs` | new: the `impl` of the port |
| `src/audit.rs`, `caller.rs`, `grants.rs`, `gate.rs`, `eval.rs`, `pump.rs`, `windows.rs` | lose the items above and import them; drop the imports that fall idle (`answer_request_request` in `pump.rs`; `RequestTransport` stays in `windows.rs`, where `attach` takes one) |
| `src/native.rs`, `src/service.rs` | imports only |
| `tests/{audit, eval_calls, eval_routing, gate_conditions, request_pump, window_routing}.rs`, `tests/support/mod.rs` | the moved names in the `use` lines |

Outside it: `packages/tddy-daemon/tests/app_debug_settings_acceptance.rs`, the `use` lines. `BUILD.bazel` of the crate and of the root are in § 5.
No moved item has a private or `pub(crate)` member. The unit tests of `grants.rs`, `pump.rs` and `windows.rs` stay where they are.

Then § 3: `src/exec_tool.rs` (lines 195 and 335), `src/families.rs` (258), `src/exec_tool/app_debug.rs` (every `.gate()` and `.pump()` call, and the
two `Arc<AppDebug>`), `src/exec_tool/app_debug_eval.rs`, `src/exec_tool/project_home.rs` (286), and `tddy-daemon/src/runtime/mount_app_debug.rs` (69).

**M3. The five suites, 5 files.** `git mv packages/tddy-daemon-rpc/tests/<suite>.rs packages/tddy-daemon-rpc/whole/wiring-tests/tests/<suite>.rs` for the
table of § 4. Edited in them: the moved names in the `tddy_app_debug` import, and `attach_app_debug(tools.clone())` at gate 62 and 419, logs 104,
eval 96 and inspect 84. `session_agent_conversation_acceptance.rs` is not edited.

**After the moves**, the first two searches find nothing and the third finds only names that stay:

```sh
grep -rnE 'tddy_(app_debug|discovery)::' packages/tddy-daemon-rpc/{src,tests} | grep -v '::api::'
grep -rnE 'tddy_discovery::(catalog_|Catalog|build_catalog|CATALOG)' packages
grep -rn 'tddy_app_debug::{' -A4 packages --include=*.rs
```

### Gates

`//tools/flat-dependencies:all`; the tests of `tddy-app-debug` (its api too), `tddy-discovery`, `tddy-daemon-rpc` and `whole/wiring-tests`, in batches;
in `tddy-daemon`, `app_debug_settings_acceptance`, `test_placement` and `unbundle_endpoint`; a build of `tddy-daemon` and `whole/worktree-tests`.
`scripts/run-ci-script-checks.sh` before every push, because manifests change.

## Decisions

- **One node for both rows.** They edit the same manifests and `families.rs`, and P133 is small beside P123. Two PRs would conflict there for nothing.
- **The catalogue adapter moves to `tddy-daemon-rpc`, and not into `tddy-discovery/api`.** Its only implementor is here, the other two families keep
  their adapters here, and the record on draining `tddy-discovery` names this crate as a destination. In the interface it would be behaviour, and a
  port that nothing in `tddy-discovery` calls.
- **One port for the app debug tools, with the gate's calls and not the gate.** `AppDebugGate` borrows the instance and cannot be a trait object's
  return value without a second port. The handler's order of decide, answer and finish stays visible where it is.
- **`session_name`, and not `SessionFacts` with `SessionSource`.** The handler reads one field of it.
- **The serving modules stay in `tddy-daemon-rpc`.** In `tddy-app-debug` they would need `AppDebugPort` and the tool names of `tddy-tool-engine`,
  a new forbidden edge.
- **`DirectoryHarnessProfiles` is called directly.** It is in the interface for that purpose, and it is what `load_harness_profiles_on` does. Taking the
  host's `HarnessProfileSource` instead would turn a host without one from a list without profiles into an error, which is a change of behaviour.
- **The suites go to `whole/wiring-tests`, and not to a part of their own.** That part already holds suites over the real turn loops, and its
  manifests gain two lines.
- **No row is left out.**
- **Hand moves, with no engine attempt.** The operator's decision of 2027-01-02, while the engine session investigates its stalls:
  - M1, the catalogue adapter and its test: hand move (operator, engine under investigation).
  - M2, the values of `tddy-app-debug` to its interface: hand move (operator, engine under investigation). 27 files, so its shape is above for the engine session.
  - M3, five suites to `whole/wiring-tests`: hand move (operator, engine under investigation).
- **The moved names are not re-exported from their old paths.** `tddy_app_debug::AuditOutcome` and the like become `tddy_app_debug::api::…` for the
  wiring callers also; they need no new dependency, since the implementation re-exports its `api`.

- **Contract self-review.** With the two row files gone, `guard_test` is the one test of `//tools/flat-dependencies:all` that fails, on exactly
  `tddy-daemon-rpc` → `tddy-app-debug` and `tddy-daemon-rpc` → `tddy-discovery`; 64 of its 65 cases and the other three targets pass. `LOCKED_ROWS`
  is not edited. No stubs, so nothing of the new interface is compiled yet: its signatures were checked by reading the code only.

## Risks

- **The move of the audit and gate values touches a security boundary.** Only values move; the gate's conditions, the write-ahead record and the
  in-memory grants stay where they are. `gate_conditions`, `audit` and `app_debug_gate_acceptance` pin them, and no assertion changes.
- **A hand move can lose or change something silently.** Compare the test names of `tddy-app-debug`, `tddy-discovery`, `tddy-daemon-rpc` and
  `whole/wiring-tests` before and after: the sum is the same. Read the diff with `git diff -M --color-moved`: the moved bodies show no edits.
- **`whole/wiring-tests` grows by five suites**, and it is one of the largest builds of the workspace.
- **Rebases over #1711 and the `#queue-truth` PRs** conflict in neighbouring lines of `exec_tool.rs`, `families.rs` and the manifests. After each, check
  that both row files stay absent.
