# flat-t4 AC: tddy-agent-launch off tddy-pty's implementation (#flat-t4 46)

**Type**: Refactor
**Complexity**: 1/5
**Snapshot mode:** full

## Responsibility

- `tddy-pty/api` gains `TERMINAL_VARIABLES`, the names and values of the terminal a PTY child is told it runs in.
- `tddy-agent-launch` takes that constant and `ExitCodeInOutput` (already in the api) from `tddy-pty/api`.
- No behaviour changes.

## Rows cut

P421 `tddy-agent-launch` -> `tddy-pty`.

**Left out:** P434 `tddy-cli-sessions` -> `tddy-pty`; its row file stays byte-identical (see Decisions).

## Boundaries

- Classes: `tddy-agent-launch` and `tddy-pty` are deep modules. No class changes and no new package.
- New edge: `tddy-agent-launch` -> `//packages/tddy-pty/api:api` (interface), in place of `//packages/tddy-pty`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No external crate is added. No re-export: `tddy-pty` imports the constant for its own use, and its `terminal_variables` module becomes private.
- Size (`lines.py`, production): `tddy-pty` 685 and its api 166; two lines of code move between them. `tddy-agent-launch` (35,978, over the limit) gets path changes only. Treatment: none.
- Out of scope: P443 `tddy-coder` -> `tddy-pty` (n54).

## Placement

**Streak:** `#flat-t4` — node 46
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/pty-callers`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. Shared files with open PRs:

| Node | Shared files | Order |
|---|---|---|
| #1592 | `tddy-agent-launch` `BUILD.bazel`, `Cargo.toml` and `src/remote_agent_launch.rs` | different lines; whoever lands second takes master in and keeps both |

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the row file, so `//tools/flat-dependencies:guard_test` fails on exactly that edge until `/green` cuts it. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** nothing. The node map has n62 waiting for this node; n62 cuts P65 only, and with P434 standing it can go on calling `tddy-pty` (see Decisions).

## Plan

### 1. `tddy-pty`

New `api/terminal_variables.rs`, exported from `api/mod.rs`, with the constant and its doc comment moved unchanged:

```rust
pub const TERMINAL_VARIABLES: [(&str, &str); 2] =
    [("TERM", "xterm-256color"), ("COLORTERM", "truecolor")];
```

`src/terminal_variables.rs` keeps `pub(crate) fn set_terminal_variables(cmd: &mut CommandBuilder)` and imports the constant from `crate::api`. `pub mod terminal_variables` in `src/lib.rs` becomes `mod terminal_variables`: nothing else outside the crate names it.

### 2. `tddy-agent-launch`

Every use of `tddy_pty` in the crate, its tests included, is in `src/remote_agent_launch.rs`:

| Item | Where | Becomes |
|---|---|---|
| `terminal_variables::TERMINAL_VARIABLES` | `target_login_exec`, and its doc comment | `tddy_pty_api::api::TERMINAL_VARIABLES` |
| `ExitCodeInOutput { client_code: i32, marker: String }` | field of `TransportClient`; built in `client_argv_and_env` | `tddy_pty_api::api::ExitCodeInOutput` |
| `runtime::set_terminal_variables` (comment only, a stale path) | unit test `the_agent_on_a_target_is_told_the_terminal_it_draws_on` | names `TERMINAL_VARIABLES` |

`BUILD.bazel`: `//packages/tddy-pty` becomes `//packages/tddy-pty/api:api`. `Cargo.toml` keeps `tddy-pty`, as the other api-only callers do (the interface has its Bazel form alone); its `ExitCodeInOutput` comment sits above `tddy-process-capture` today and moves to the right line.

### 3. Suites

None moves. `the_agent_on_a_target_is_told_the_terminal_it_draws_on` (agent-launch) and `a_child_on_a_cleared_base_sees_only_its_spec_env_and_the_terminal_variables` (`tddy-pty/tests/pty_env_base.rs`) pin the values on both sides.

### 4. Docs at wrap

`packages/tddy-pty/docs/architecture.md`: the api's list gains the constant.

### 5. Gates

Guard; `-Dwarnings` builds of `//packages/tddy-pty/api`, `//packages/tddy-pty` and `//packages/tddy-agent-launch` with their test targets; the tests of `tddy-pty` and the unit target of `tddy-agent-launch`.

## Decisions

- **P434 is left out: it is its own cascade.** The production half would fit behind the port. `tddy-cli-sessions` uses `PtyRuntime::spawn_with_exit_hook` (on `PtySpawner` already), `PtyRuntime::adopt_with_exit_hook` and `AdoptedPtySpec` (they would join the port), `strip_resize` (the library `tddy-pty-terminal`), and values that are in the api. The tests do not fit:
  - Once `tddy-cli-sessions` no longer links `tddy-pty`, each test that runs a terminal through `CliSessionManager` must be handed a real spawner. In a deep module that is a new forbidden edge, so the test has to move to wiring tests.
  - In deep modules, 37 files construct the manager and call one of its spawning methods directly: 15 in `tddy-cli-sessions` (5 of them in-crate unit tests), 19 in `tddy-session-lifecycle`, 2 in `tddy-agent-launch`, 1 in `tddy-daemon-rpc`. Suites that reach a spawn through a session RPC come on top.
  - A test spawner in a library for tests is no way out: it may not depend on an interface, where `PtySpawner` is, and it would repeat the pump.
  - #1548 restored the row for the same reason.
- **Follow-up node n46b cli-sessions-pty-port** (P434): `PtySpawner` gains `adopt_with_exit_hook`, wiring injects `NativePtySpawner`, and the suites that run real terminals move to wiring tests. Best after n71 (the `CliSessionManager` port), when the suites of the crates above can hold a fake.
- **The port does not gain `adopt_with_exit_hook` here.** With P434 standing it would have no caller.
- **Contract self-review:** the one deleted file is the one row of `Rows cut`; P434's and P443's are untouched. `guard_test` fails on `tddy-agent-launch` -> `tddy-pty` and nothing else, and the other three targets of `//tools/flat-dependencies:all` pass. Each use of `tddy_pty` in `tddy-agent-launch` has a line in the Plan. `LOCKED_ROWS` is not edited.
- **`TERMINAL_VARIABLES` is an api value, not a library's.** `tddy-pty` owns the terminal it emulates, and an interface holds a module's protocol constants. Rejected: `tddy-pty-terminal`, which is a codec and a descriptor helper.

## Risks

- None in behaviour: a constant moves and two paths change. A merge with #1592 in the shared manifests is the only expected conflict.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row file in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
