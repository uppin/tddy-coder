# flat-t4 n47b: the persistent tool home is a rule of declared tools (#flat-t4 47b)

**Type**: Refactor
**Complexity**: 1/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` stops naming `tddy-sandbox-recipes`. It uses one function of it: where a tool's persistent home lives.
- That function moves beside the declaration it answers, `HomeSection::Persistent { key }`, in the library `tddy-actions/tools`,
  which agent launch, the recipes and the daemon's sandbox all depend on already.
- No behaviour changes: the module moves as it is.

## Rows cut

| Row | From | To |
|---|---|---|
| P22 | `tddy-agent-launch` | `tddy-sandbox-recipes` |

**P160 (`tddy-daemon-sandbox`) is left to node 47c.** It is a cascade of its own; see _Decisions_ for its size and a way to cut it
without a port on every host.

## How large it is

By grep on `5cff3c985`:

- `homes` is named by one production file of agent launch (`jail_launch.rs`), one of the daemon's sandbox (`tool_jail.rs`), one of
  the recipes (`tool_grants.rs`) and one suite (`persistent_home_unit`). Seven Rust files change in all.
- `jail_home`, the function in agent launch that calls it, has one caller. Its signature stays.
- Files that build a session host: 142 call `DaemonSessionHost::new`. **None changes.**
- **A compile-only implementer can do it.** Locally: the moved suite, which takes a second, and the guard. CI runs the rest.

## Boundaries

- Classes touched: `tddy-actions/tools` (library); `tddy-sandbox-recipes`, `tddy-daemon-sandbox`, `tddy-agent-launch` (deep
  modules).
- **No new edge**, no new package, no external crate new to a package, no new allowlist row. `tddy-actions/tools` has
  `tddy-fs/contract` and `thiserror`; the three callers have `tddy-actions/tools`.
- It adds no edge from a deep module to the implementation of another.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-actions/tools` | 908 / 731 | 960 / 830 |
| `tddy-sandbox-recipes` | 611 / 974 | 560 / 875 |
| `tddy-daemon-sandbox` | 5,001 / 1,911 | the same |
| `tddy-agent-launch` | 36,164 / 18,940 (over the limit) | the same |

  Treatment of the package over the limit: none. One import changes.

## Placement

**Streak:** `#flat-t4`, node 47b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/sandbox-recipes-port`
**Why standalone:** it needs nothing.

## Dependencies

It needs no open PR. Expected overlap: `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` and `Cargo.lock`, with #1651, with
34b (#1660) and with 34c (#1661). One line each. No source file is shared with #1651 or #1655.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P22.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

Any time. One lane, less than an hour of an implementer's work.

## Plan

### 1. The move

`packages/tddy-sandbox-recipes/src/homes.rs` becomes `packages/tddy-actions/tools/src/homes.rs`, unchanged:

```rust
pub const HOMES_DIR: &str = "homes";
pub enum HomeError { BothExist { legacy: PathBuf, home: PathBuf }, Io { path: PathBuf, message: String } }
pub fn legacy_home(tddy_home: &Path, key: &str) -> PathBuf;
pub fn persistent_home_on(fs: &dyn tddy_fs_contract::Fs, tddy_home: &Path, key: &str) -> Result<PathBuf, HomeError>;
```

- `tddy-actions/tools/src/lib.rs` gets `pub mod homes;`, and a sentence in its doc comment: where a persistent home lives.
- `tddy-sandbox-recipes` drops `pub mod homes`. There is no re-export.

### 2. Callers

| File | Becomes |
|---|---|
| `tddy-agent-launch/src/jail_launch.rs` | `tddy_actions_tools::homes::{persistent_home_on, HomeError}` |
| `tddy-daemon-sandbox/src/tool_jail.rs` | `tddy_actions_tools::homes::HomeError`; the edge P160 stays |
| `tddy-sandbox-recipes/src/tool_grants.rs` | `tddy_actions_tools::homes::{persistent_home_on, HomeError}`, and the doc link |

### 3. The suite

`tddy-sandbox-recipes/tests/persistent_home_unit.rs` moves to `tddy-actions/tools/tests/`, with its import changed. It has
what it needs there: `tddy-fs-testing`, `tempfile`, `pretty_assertions`. The recipes' own suites keep proving `lower_home`.

### 4. Manifests and docs

- `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` lose `tddy-sandbox-recipes`; `Cargo.lock`.
- If nothing else in `tddy-sandbox-recipes` uses `thiserror`, it leaves that `Cargo.toml`.
- `bazel/acceptance/{core-crates,flat-api-actions-api,flat-deps-fs-agent-backend-crates,flat-ports-sandbox-ports}.txt`: the label of
  the suite.
- `docs/ft/coder/sandbox-builder.md`: the crate of `persistent_home_on`. `packages/tddy-daemon-sandbox/docs/architecture.md`,
  _Still open_: what 47c is.
- For `/green`: `//tools/flat-dependencies:all`, `//packages/tddy-actions/tools:all`, `//packages/tddy-sandbox-recipes:all`; the
  test targets of `tddy-daemon-sandbox` and `tddy-agent-launch` built.

## Decisions

- **Split by row.** P22 is one function. P160 is the crate's whole purpose.
- **An existing library, not a new part or a port.** A part `tddy-sandbox-recipes/homes` would be a package for one function. A
  port would need an injection on a host that 142 files build. `tddy-actions/tools` declares the home and reads its own override
  files through the same `Fs` port.
- **A library may hold it.** It keeps nothing and reaches the disk only through the port it is handed, as
  `tddy-sandbox/rules` does when it creates the directory of the egress log. The risk: it also moves a legacy home once, and refuses
  when both exist. A strict reader can call that a decision; the answer depends on the arguments alone.
- **P160 is node 47c, about 3/5.** `tddy-daemon-sandbox` calls the recipes from five files: `sandbox_plan_builder`, `runner_spawn`,
  `tool_jail`, `build_action_sandbox`, `workspace_tool_sandbox`. Two ways to cut it:
  1. A `SandboxRecipes` port with an api, as `architecture.md` sketches. It has about nine methods. Its callers are
     `tddy-agent-launch`, `tddy-sandbox-app` and `tddy-tools-cli`, and the suites that only plan a jail need it too. A
     process-wide install, like the one of `SandboxBackend`, fails at run time where it is missing.
  2. **Preferred, to be proven by 47c's plan:** make the lowering a library. The plan values move from `tddy-sandbox/api`
     (`builder.rs`, `network.rs`, `error.rs`, 732 lines that name only the contract and the rules) to `tddy-sandbox/contract`. The
     provider route's values (`tddy-agent-backend/api/provider_route.rs`, 188 lines) need a contract as well. The one call of a
     program, `otool -L` in `HostBinaryLibraries`, goes behind `SandboxPorts`, which is built in two places. No host gets
     an argument, and no suite needs a double.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file. A grep for `sandbox_recipes` in `tddy-agent-launch`, tests
  included, finds the one import of step 2. Nothing is left unproven but the compile.

## TODO

- [ ] The move, three callers, the suite.
- [ ] `lines.py`; numbers corrected here. Manifests, acceptance labels, docs; guard green with P22 gone.
- [ ] Follow-up **47c**: P160.
