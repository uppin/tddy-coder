# flat-t4 n79a: the session host and the RPC families name the protocol crate (#flat-t4 79a)

**Type**: Refactor
**Complexity**: 1/5 (many files, one kind of edit)
**Snapshot mode:** full

## Responsibility

- `tddy-session-lifecycle` and `tddy-daemon-rpc` name the generated protocol where it is defined, `tddy-service-interface`, and no longer
  depend on `tddy-service`.
- No code moves, no new port, no behaviour change, no RPC change.

## Rows cut

| Row | From | To |
|---|---|---|
| P143 | `tddy-daemon-rpc` | `tddy-service` |
| P302 | `tddy-session-lifecycle` | `tddy-service` |

P302 is one row of n79 and P143 one of n83. The other rows of those nodes need more than this and stay with them.

## Why it is only a repoint

`tddy-service` re-exports `tddy-service-interface`. By grep for `tddy_service::` on `0e1dcf098`, `src/` and `tests/`:

| Crate | `src/` files | `tests/` files | Lines |
|---|---|---|---|
| `tddy-daemon-rpc` | 97 | 64 | 406 |
| `tddy-session-lifecycle` | 41 | 71 | 312 |

Every one of these lines names one of the items below. None names an implementation of `tddy-service`, and there is no glob, alias or
`extern crate`.

| Today, `tddy_service::…` | Becomes, `tddy_service_interface::…` |
|---|---|
| `proto::…` | the same path |
| `gen::…` | the same path |
| `session_activity::…`, `session_agents::…` | the same path |
| `to_rpc_status` | the same path |
| `RESERVED_DAEMON_IDENTITY_PREFIX`, `SESSION_FILES_SERVICE` | the same path |
| `SessionFilesServiceServer`, `DemoVmServiceServer` | the same path |
| `ActivityServiceServer` | `proto::activity::ActivityServiceServer` |
| `SessionAgentServiceServer` | `proto::session_agents_svc::SessionAgentServiceServer` |

The last two are not at the root of the interface. Each has one use: `svc_activity_ports.rs` and `svc_session_agent_ports.rs` in
`tddy-session-lifecycle/src/connection_service/`.

## Boundaries

- Classes touched: `tddy-session-lifecycle`, `tddy-daemon-rpc` (deep modules); their `whole/` parts (wiring, tests only).
  `tddy-service-interface` is an `interface` and is not changed. `tddy-service` is not changed.
- Edges gained: none by the two deep modules, which list `tddy-service-interface` already. Four `whole/` parts gain it (Plan, step 3).
- It adds no edge from a deep module to the implementation of another, and it adds no allowlist row. No external crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests):

| Package | Now | After |
|---|---|---|
| `tddy-daemon-rpc` | 27,317 / 22,455 (over the limit) | about the same |
| `tddy-session-lifecycle` | 20,552 / 36,700 (over the limit) | about the same |

Treatment: none. No line of behaviour is added; the only growth is where rustfmt wraps a longer path.

## Placement

**Streak:** `#flat-t4`, node 79a
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/service-interface-callers`
**Why standalone:** it needs nothing that is not on `master`.

## Dependencies

None. What it shares with open PRs:

| PR | Overlap |
|---|---|
| #1672, #1676 | `Cargo.lock` only |
| #1664, #1670 (stopped, plans only) | their implementation will edit files of both crates; whichever lands second merges import lines |

After it, P131 (65 files in common) and P289 (64 files in common) can start without conflicts.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P143.json` and `P302.json` are deleted. `guard_test` was run and fails on exactly those edges.
- No stubs are pushed.

## Green wave

Any time. One lane. Best landed quickly, since it touches 273 Rust files.

## Plan

1. `tddy-session-lifecycle`: repoint by the table above. Drop `//packages/tddy-service` from `BUILD.bazel` and `tddy-service` from
   `Cargo.toml`. Three comments say a constant is read from `tddy-service` (`daemon_rpc_handler.rs`, `svc_activity_ports.rs`,
   `svc_session_files_ports.rs`): name the interface.
2. `tddy-daemon-rpc`: the same two manifest lines, the same repoint.
3. The `whole/` parts include support files of the crates' `tests/` with `#[path]`, so they need the interface as well. Add
   `//packages/tddy-service-interface` and the Cargo line to `tddy-daemon-rpc/whole/wiring-tests` and to
   `tddy-session-lifecycle/whole/` `jail-tests`, `tools-cli-tests` and `worktree-tests`. The other two parts list it. All six keep
   `tddy-service`, which their own suites name; they are wiring and hold no row.
4. `Cargo.lock`: drop `tddy-service` from the two crates and add the interface to the four parts.
5. Merge an import with an existing one of the same module where a file already names the interface. Format the changed files.

No suite moves and no assertion changes.

### Checks

- `//tools/flat-dependencies:all`, green with the two rows gone.
- Build of every target of both crates and of the six `whole/` parts, then the tests of both crates. `tddy-daemon` and the other callers:
  build only.
- `scripts/run-ci-script-checks.sh`, because Cargo manifests change.
- `grep -rn 'tddy_service::' packages/{tddy-daemon-rpc,tddy-session-lifecycle}/{src,tests}` finds nothing.

## Decisions

- **Both rows in one PR.** The edit is the same, and `tddy-daemon-rpc` is rebuilt by a change to `tddy-session-lifecycle` anyway. Two PRs
  (112 and 161 files) would also work, at the price of a second CI run.
- **The root of the interface does not gain the two missing re-exports.** Each has one use, and the full path works.
- **`tddy-service` keeps re-exporting the interface.** Other crates still use those paths.
- **The `whole/` parts' own suites are left as they are.** They hold no row, and it would add 122 files.
- **Open, for the orchestrator:** the streak's rule is the Edit tool only for Rust. 718 lines in 273 files by single edits is slow. A
  scripted replacement of the path prefix `tddy_service::` moves no code, but the rule as written forbids it, so the builder needs a ruling
  before starting.
- **Self-review of the contract, by the planner:** the two rows deleted are the two in the table, the guard reports these two edges and no
  other, and no stub or manifest is changed. No row is left out. The repoint was checked by grep only: nothing was compiled.
