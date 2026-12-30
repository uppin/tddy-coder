# flat-t4 n51: the terminal service off the TUI, its presenter suites in a wiring part (#flat-t4 51)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-tui` gets an `api/`: a running virtual TUI's channels, the port that opens one, and the repaint request.
- `tddy-service`'s terminal service is given that port. It no longer builds a virtual TUI, nor sees a `ViewConnection`.
- The `tddy-service` tests that run a real `TddRecipe` move to a tests-only wiring part.
- No behaviour changes on any transport.

## Rows cut

| Row | Edge |
|---|---|
| P243 | `tddy-service` -> `tddy-tui` |
| T28 | `tddy-service` -> `tddy-workflow-recipes` (tests) |

No row of the node is left out. The one other row that points to `tddy-tui` is P84 (`tddy-coder`), which is n54's.

## Boundaries

- Classes: `tddy-service`, `tddy-tui` and `tddy-coder` are deep modules; `tddy-tui-testkit` and
  `tddy-livekit-compat-tests` are wiring nodes (tests only), and so is the new part.
- New edges: `tddy-service` -> `//packages/tddy-tui/api:api`; `tddy-tui-testkit` -> the same api, and its tests ->
  `//packages/tddy-tui`; the new wiring part's own. It adds no edge from a deep module to the implementation of another,
  and no allowlist row.
- P242 (`tddy-service` -> `tddy-core`) stands: `convert`, `service`, `service_acp` and others still name the presenter.
- Not touched: the virtual TUI's rendering and input parsing, the wire format, the snapshot stamping, `tddy-spawn`,
  `tddy-supervisor`, `tddy-remote-shell`, and the SSH/Coder protocol.
- Size (production lines, `lines.py`): `tddy-service` 1,958, `tddy-tui` 4,914, `tddy-coder` 6,696. Treatment: none.

## Prerequisites

- [oversized-file: virtual_tui](../../../packages/tddy-tui/docs/code-issues/oversized-file-virtual-tui.md): loses the
  constant; the moved function goes to a new file.
- [oversized-file: run](../../../packages/tddy-coder/docs/code-issues/oversized-file-run.md): two calls change, under the
  streak's 5-line bound. Both records are unclaimed; re-measure at wrap.

## Placement

**Streak:** `#flat-t4`, node 51
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/service-own-edges`
**Why standalone:** it needs no other node.

## Dependencies

No PR has to land first. Overlap with open PRs; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1616 (n38, ready) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json`. It edits `tddy-livekit-compat-tests/tests/livekit_test_placement.rs`; this node edits only that package's `examples/rpc_demo.rs` |
| #1615 (n40, draft; planned edits) | root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock`, `crates.json` |
| #1617 (n49, draft; planned edits) | root `BUILD.bazel`, `Cargo.lock` |
| #1618 (n55, draft; planned edits) | root `BUILD.bazel`, `Cargo.lock`, `crates.json` |
| #1612 (n63, ready) | none |
| #1564 (draft) | `Cargo.lock` |

n54 (`tddy-coder`'s assembly, unplanned) moves the two call sites of step 3 again.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `guard_test` fails on exactly those edges until `/green`
cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. **Greenable independently:** yes. **Blocks:** no node.

## Plan

### 1. `tddy-tui/api` (new; `tokio` from the parent's manifest, no in-repo dependency)

```rust
/// A running VirtualTui session: send keyboard bytes via `input_tx`,
/// receive ANSI output bytes via `output_rx`, signal `shutdown` to stop.
pub struct VirtualTuiSession {                       // from tddy-service/src/terminal_service.rs, unchanged
    pub input_tx: mpsc::Sender<Vec<u8>>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    pub shutdown: Arc<AtomicBool>,
}
pub const VIRTUAL_TUI_REPAINT_REQUEST: &[u8] = b"\x1b]repaint\x07";   // from tddy-tui/src/virtual_tui.rs, unchanged

/// Opens virtual TUIs, each on a view of its own.                      // new
pub trait VirtualTuis: Send + Sync {
    /// Starts one, or `None` when there is no view to attach it to.
    fn open(&self) -> Option<VirtualTuiSession>;
}
```

### 2. `tddy-tui/src`

- `virtual_tui_session.rs` (new):

```rust
// from tddy-service/src/terminal_service.rs; signature and body unchanged
pub fn start_virtual_tui_session(
    fs: Arc<dyn Fs>,
    factory: &(dyn Fn() -> Option<ViewConnection> + Send + Sync),
    mouse: bool,
) -> Option<VirtualTuiSession>

/// Virtual TUIs on the views of one presenter.                         // new
pub struct PresenterVirtualTuis { fs: Arc<dyn Fs>, factory: Arc<dyn Fn() -> Option<ViewConnection> + Send + Sync>, mouse: bool }
impl PresenterVirtualTuis { pub fn new(fs, factory, mouse) -> Self }   // the three fields, in that order
impl VirtualTuis for PresenterVirtualTuis                              // `open` is start_virtual_tui_session
```

- `lib.rs`: `pub use tddy_tui_api::api;`, and exports of the two new names. The root re-export of
  `VIRTUAL_TUI_REPAINT_REQUEST` goes; `virtual_tui.rs` and `tests/virtual_tui_full_repaint.rs` name it by its api path.
- `run_virtual_tui` keeps its signature. Its direct users are `start_virtual_tui_session` and the crate's two suites
  `virtual_tui_full_repaint.rs` and `virtual_tui_ctrl_c_kills_child.rs`.

### 3. The callers

`tddy-service/src/terminal_service.rs` is the crate's only file that names `tddy-tui`:

```rust
impl TerminalServiceVirtualTui {
    pub fn new(tuis: Arc<dyn VirtualTuis>) -> Self                               // was (fs, factory, mouse)
    pub fn with_output_hook(tuis: Arc<dyn VirtualTuis>, hook: OutputChunkHook) -> Self   // was (fs, factory, mouse, hook)
}
```

- Both `stream_terminal_io` impls (rpc and tonic) call `self.tuis.open()` and keep their
  `internal("connect_view not available")` answer to `None`.
- `lib.rs` stops exporting `start_virtual_tui_session` and `VirtualTuiSession`. `tddy-fs-contract` leaves the manifests:
  this file was its only user.

| Caller | Change |
|---|---|
| `tddy-coder/src/run.rs`, 2 sites (`run_daemon`, `run_full_workflow_tui`) | `new(Arc::new(tddy_tui::PresenterVirtualTuis::new(fs, factory, mouse)))` |
| `tddy-coder/src/livekit_terminal.rs` | the same value to `with_output_hook`; its own signature is unchanged |
| `tddy-livekit-compat-tests/examples/rpc_demo.rs` | `connect_livekit` as above; `connect_in_process` imports the function from `tddy_tui` and the session from `tddy_tui::api` |
| `tddy-tui-testkit/src/tui_testkit.rs`, `src/lib.rs` (doc link) | `VirtualTuiSession` from the api; the library drops `tddy-service` |
| `tddy-tui-testkit/tests/virtual_tui.rs`, `tests/large_echo_direct.rs` | import path of `start_virtual_tui_session` only |

### 4. Suites

`TddRecipe` is the only item `tddy-service` uses from `tddy-workflow-recipes`, in three modules of
`src/integration_tests.rs`. They go to the new part `tddy-service/whole/wiring-tests`:

| Module | Goes to |
|---|---|
| `tests` (1 test) with `test_util` of `lib.rs`, which only it uses | `tests/tddy_remote_over_grpc_acceptance.rs` |
| `tddy_remote_livekit_acceptance`: the submit test | `tests/tddy_remote_over_rpc_bridge_acceptance.rs` |
| `session_view_adapter_surface_acceptance` (5 tests) | `tests/session_view_adapter_surface_acceptance.rs` |

- `a_workflow_host`, which all three use, goes to the part's `tests/support/mod.rs`.
- `tddy_remote_server_has_the_fully_qualified_service_name` needs no recipe: it stays, in `codegen_acceptance`.
- Assertions, names and timings do not change. Imports name the owners: `tddy_service_interface` for the generated
  types, and `tddy_presenter`, `tddy_agent_backend`, `tddy_workflow_engine`, `tddy_log` and `tddy_workflow` in place of
  `tddy_core`.
- **New suite**, `tddy-service/tests/terminal_service_over_the_virtual_tui_port.rs`, over a scripted `VirtualTuis`:
  no view is refused with `connect_view not available`; the opening message's `request_snapshot` forwards nothing; a
  later one forwards `VIRTUAL_TUI_REPAINT_REQUEST` after the message's own data. Today only the coder rig covers this.

### 5. Manifests, lists and docs

- `BUILD.bazel`: `has_api = True` on `tddy-tui`; the labels of _Boundaries_. `tddy-service` drops `//packages/tddy-tui`
  and, from `dev_deps`, `tddy-workflow-recipes`, `tddy-git-testing` and `tddy-workspace-bins`, which only the moved
  modules use. `Cargo.toml` the same, with `async-stream`; it keeps `tddy-tui`, because an api has no Cargo package.
- The new part: `Cargo.toml`, `BUILD.bazel` (`testonly`, `lib = False`), `README.md`. Root `Cargo.toml` members, both
  root `BUILD.bazel` lists, `Cargo.lock`, and a `crates.json` row of class `wiring_tests_only`. The root list also gains
  `tddy-tui/api`. The `crates.json` notes of `tddy-service` and `tddy-tui-testkit` are corrected.
- `tddy-service/BUILD.yaml`: the two dropped libraries leave its `deps`.
- At wrap: `tddy-tui/docs/architecture.md`, and the two `docs/dev/todo/` entries this closes:
  `2026-09-10-tddy-service-depends-on-tddy-tui-so-every-service-crate-builds-the-tui.md` and
  `2026-09-10-three-crates-gained-a-transitive-tddy-tui-dependency.md`.

## Decisions

- **The port takes no `ViewConnection`.** That type is `tddy-presenter`'s implementation, which has no api, and an api
  may not name it. The filesystem, the view factory and the mouse flag are therefore the implementation's fields.
  Rejected: a presenter api here. It is the work of n25b (P242, P385), and P243 does not need it.
- **The port and the session are `tddy-tui`'s,** not `tddy-service`'s: the module that does the work owns its interface,
  and the testkit can then drop `tddy-service`.
- **`start_virtual_tui_session` stays a function.** Twelve test calls and `rpc_demo` hold a borrowed factory; only their
  import changes.
- **`tddy-coder` builds the `PresenterVirtualTuis`.** It creates the view factory, and P84 already lets it name
  `tddy-tui` for the event loop. n54 moves both to the wiring. Rejected: a further argument through `run_main`.
- **The recipe suites move whole; no stub recipe.** They check that a real workflow's events reach a view.
- **One visible difference:** the trace line `start_virtual_tui_session: ViewConnection obtained` is logged under the
  target `tddy_tui` and not `tddy_service`.
- **Contract self-review:** every `tddy_tui` and `tddy_workflow_recipes` use in `tddy-service`, tests included, was listed
  by grep: one `use` line with two names, and three `use` lines with one. Every caller of the changed names, in `src`,
  `tests` and `examples`, is in step 3 or 4. The api holds a struct, a constant and a trait, and no function. No row
  cascades, so there is no follow-up node.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P243` and `T28`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
