# flat-t4 n54c: a run is handed its terminal UI (#flat-t4 54c)

**Type**: Refactor
**Complexity**: 1/5
**Snapshot mode:** full

## Responsibility

- `tddy-coder` gets a port for the terminal UI it runs in its own terminal, `LocalTui`. It no longer names `tddy-tui`.
- `tddy-coder-cli` implements the port over `tddy-tui` and hands it to a run in `RunEngines`, for `tddy-coder` and `tddy-demo`.
- No code moves between files. No behaviour changes, and no RPC.

## Rows cut

| Row | From | To |
|---|---|---|
| P84 | `tddy-coder` | `tddy-tui` |

## How large it is

By grep for `tddy_tui` and `disable_raw_mode` on `0e1dcf098`, comments left out. Nothing in `tddy-coder/tests`, and no unit test, names either.

| Use | Where |
|---|---|
| `pub use tddy_tui::disable_raw_mode;` | `tddy-coder/src/lib.rs:42`. No other crate imports it from `tddy_coder` |
| `use crate::disable_raw_mode;` | `tddy-coder/src/run.rs:37` |
| `disable_raw_mode()` in the panic hook and in the Ctrl+C handler | `run_main`, `run.rs:474` and `:492` |
| `tddy_tui::run_event_loop(…)` | `run_full_workflow_tui`, `run.rs:3479` |

`RunEngines` is built in one place, `tddy-coder-cli/src/engines.rs` (`wire_engines`), and taken apart in two, `run_daemon` (`run.rs:1602`) and
`run_full_workflow_tui` (`run.rs:3070`). No test builds one.

## Boundaries

- Classes touched: `tddy-coder` (deep module), `tddy-coder-cli` (wiring). Neither changes its class. `tddy-tui` and `tddy-demo` are not edited.
- Edges gained: none. `tddy-coder-cli` → `tddy-tui` is there today.
- It adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- `tddy-coder` keeps `crossterm`: the panic hook and the Ctrl+C handler leave the alternate screen with it.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-coder` | 6,582 / 8,246 | 6,595 / 8,246 |
| `tddy-coder-cli` | 518 / 3,555 | 550 / 3,630 |

Treatment: none needed.

## Placement

**Streak:** `#flat-t4`, node 54c
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/coder-tui`
**Why standalone:** its need, n54b (#1631, the RPC surfaces), is on `master`.

## Dependencies

It compiles on `master` with no open PR. Nothing blocks the start. Overlaps:

| PR | Files | How |
|---|---|---|
| #1672 (n54g) | `tddy-coder/BUILD.bazel`, `tddy-coder/Cargo.toml`, `tddy-coder/src/lib.rs`, `Cargo.lock`, `docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md` | one line each, not the same lines. In both manifests the lines are close, so a conflict is likely and trivial. It edits neither `run.rs` nor `tddy-coder-cli` |
| #1664, #1670 | none | neither their diffs nor their plans name these packages |

The other `tddy-coder` nodes that edit `run.rs` (n54d, n54e, n54f, n54h) land one at a time with this one.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P84.json` is deleted. `guard_test` was run and fails on exactly that edge.
- No stubs are pushed.

## Green wave

Any time. If #1672 lands first, rebase before the manifests are edited. One lane.

## Plan

Everything below is new code or an edit in place. The restructure engine is not needed.

### 1. The port: `tddy-coder/src/local_tui.rs` (new)

Beside `rpc_surfaces.rs` and `session_build_server.rs`, in the same form. `pub mod local_tui;` in `lib.rs`, with
`pub use local_tui::{LocalTui, LocalTuiSession};`.

```rust
/// What the terminal UI of a run shows.
pub struct LocalTuiSession {
    pub view: tddy_core::ViewConnection,
    /// Shows the debug area.
    pub debug: bool,
    pub mouse: bool,
}

/// The UI a run shows in the terminal it was started in, implemented by the binary's wiring.
pub trait LocalTui: Send + Sync {
    /// Draws until the person quits or `shutdown` is set. Ctrl+C sets `shutdown`.
    fn run(&self, session: LocalTuiSession, shutdown: &AtomicBool) -> anyhow::Result<()>;
    /// Gives the terminal back the mode it had before [`LocalTui::run`]. Does nothing when it is not
    /// drawn on.
    fn restore_terminal(&self) -> std::io::Result<()>;
}
```

The signatures they stand for, copied from `tddy-tui`:

```rust
pub fn run_event_loop(
    fs: Arc<dyn Fs>,
    conn: ViewConnection,
    shutdown: &AtomicBool,
    byte_capture: Option<ByteCallback>,
    debug: bool,
    mouse: bool,
) -> anyhow::Result<()>

pub fn disable_raw_mode() -> io::Result<()>
```

`byte_capture` is `None` at the only call, so the port has no such field. `fs` is the adapter's, as it is in `ServiceSurfaces`.

### 2. `tddy-coder`

- `run.rs`, `RunEngines`: `pub local_tui: std::sync::Arc<dyn LocalTui>`; its doc says so.
- `run_main`: a clone of `engines.local_tui` for the panic hook and one for the Ctrl+C handler, each taken before its closure.
  `let _ = disable_raw_mode();` becomes `let _ = local_tui.restore_terminal();`, in the same place. The order of the steps stays.
- `run_daemon`: `local_tui: _`.
- `run_full_workflow_tui`: `local_tui.run(LocalTuiSession { view: conn, debug: is_debug_mode(args), mouse: args.mouse }, shutdown.as_ref())?;`
- `use crate::disable_raw_mode;` and the re-export in `lib.rs` go. They are not replaced: nobody else used the name.
- `BUILD.bazel` and `Cargo.toml` lose `tddy-tui`; `Cargo.lock` follows.

### 3. `tddy-coder-cli`

`src/local_tui.rs` (new), exported from `lib.rs` beside `ServiceSurfaces`:

```rust
/// [`LocalTui`] over `tddy-tui`, with its files read through `fs`.
pub struct TerminalLocalTui { fs: Arc<dyn tddy_fs::Fs> }
impl TerminalLocalTui { pub fn new(fs: Arc<dyn tddy_fs::Fs>) -> Self }
```

- `run` calls `tddy_tui::run_event_loop(self.fs.clone(), view, shutdown, None, debug, mouse)`; `restore_terminal` calls
  `tddy_tui::disable_raw_mode()`. Nothing else.
- `engines.rs`: `local_tui: Arc::new(TerminalLocalTui::new(fs.clone()))`, built before `fs` is moved into `BspBuildServer`.
- `anyhow` goes from `[dev-dependencies]` to `[dependencies]`. The crate has it today, so `Cargo.lock` does not change for it.

### 4. Tests

- No suite moves and no assertion changes.
- `tddy-e2e/coder/tests/own_terminal.rs` starts the real binary in a pseudo-terminal and reads and answers its UI. It is the net under `run`,
  and it is not edited.
- `restore_terminal` has no net today. New suite `tddy-coder-cli/tests/local_tui_restores_terminal_acceptance.rs`,
  `#[cfg(unix)]`, with the `libc` the package's tests have:
  `an_interrupted_terminal_ui_gives_the_terminal_back_as_it_was`. It opens a pseudo-terminal and reads its `termios`, starts
  `tddy-coder --agent stub --recipe tdd` on it, waits until `ECHO` is off, sends `SIGINT` to the child, waits for its end, and compares the
  flags with the first reading. It reads the terminal's output all the while, or the child blocks. The data directory is the test's own.
  Both the handler and the end of the event loop restore the mode, so the test fixes the outcome and not which one did it.
  **Write it first and see it pass on the unchanged code.**

### 5. Docs

- `packages/tddy-coder/docs/participant-host.md`: the list of what `RunEngines` holds.
- `docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md`: the **coder-tui** item goes, and the number in the title.
- `packages/tddy-coder/docs/code-issues/oversized-file-run.md`: a measurement row. `run.rs` is over its budget, and this adds about 3 lines before
  the first `#[cfg(test)]`.

### Tests to run before a push

`bazel test` on `:all` of `tddy-coder` and `tddy-coder-cli`, and by name `//packages/tddy-e2e/coder:test-own_terminal` and
`//tools/flat-dependencies:all`. Build `tddy-demo` too. `scripts/run-ci-script-checks.sh`, since a `Cargo.toml` changes.

## Decisions

- **The port is `tddy-coder`'s own, not `tddy-tui/api`'s.** Its argument is a `ViewConnection`, which `tddy-core` re-exports from
  `tddy-presenter`. An interface may not name an implementation, so `tddy-tui/api` could hold it only after the presenter's values had moved.
  `RpcSurfaces` and `SessionBuildServer` are the same kind of port for the same reason: the coder is their only user.
- **One port with two methods, not two ports.** `restore_terminal` undoes what `run` did, over a state the two share inside `tddy-tui`. Given
  apart, they could be wired to different implementations.
- **`restore_terminal` is not replaced by `crossterm::terminal::disable_raw_mode`**, though `tddy-coder` has `crossterm`. `tddy-tui` saves
  the mode itself, to keep Ctrl+C a signal; `crossterm` knows nothing of it and would restore nothing.
- **A required field of `RunEngines`, not an `Option`.** A run without a terminal UI does not compile, so there is no fallback to choose.
- **The port names `tddy_core::ViewConnection`**, as `rpc_surfaces.rs` does, over row P77, which stays. n54h repoints both.
- **Nothing is left out.** The node has one row and it is no cascade.
- **Self-review of the contract (2027-01-01):** commit 2 deletes one file. `guard_test` then names `tddy-coder` → `tddy-tui` and no other
  edge. Each of the four uses of _How large it is_ has an end in step 2. The port was written by reading the code and was not compiled.

## TODO

- [ ] The new suite, green on the unchanged code.
- [ ] Steps 1 to 3.
- [ ] Docs; the numbers corrected here.
- [ ] Guard green with the row gone.
