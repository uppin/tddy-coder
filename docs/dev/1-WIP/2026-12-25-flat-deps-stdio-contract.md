# Changeset: refactor(stdio): inject stdio endpoints through a contract and cut every visible stdio edge

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 12 crate(s), 12 allowlist row(s) cut, a new contract part + constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1374](https://github.com/uppin/tddy-coder/pull/1374) · **Branch**: `feature/flat-deps/stdio-contract` · **Title**: `refactor(stdio): inject stdio endpoints through a contract and cut every visible stdio edge (#flat-deps 4/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-stdio-contract-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-coder` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-index-daemon` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-session-tool-client` — deep_module
- `packages/tddy-stdio` — deep_module
- `packages/tddy-supervisor` — deep_module
- `packages/tddy-toolcall` — deep_module
- `packages/tddy-tools` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-stdio-contract.txt` — this node's acceptance list

## Summary

Cuts 12 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. The twelve crates take the endpoint/client from their caller instead of calling `StdioEndpoint::from_duplex` / `from_process_stdio`; the wiring nodes (`tddy-coder-cli`, `tddy-daemon`, `tddy-tools-cli`, …) construct them. `tddy-session-lifecycle`'s row P531 waits for `#1343` and is not cut here.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- `packages/tddy-stdio/api` (`:api`, interface) or a `contract` part — the node decides by whether a library for tests must implement it (contract) or not (`:api`): the endpoint and client port traits and value types dependents name (`StdioEndpoint` as a trait object or handle, `StdioRpcClient` port). `tddy-stdio` keeps `from_duplex` / `from_process_stdio` construction.
- Deleting the rows `P553`, `P563`, `P478`, `P543`, `T69`, `P456`, `P508`, `P467`, `P435`, `P444`, `P566`, `P423` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P553` | `tddy-supervisor` (deep_module) | `tddy-stdio` | 6,276 / 6,637 |
| `P563` | `tddy-toolcall` (deep_module) | `tddy-stdio` | 1,572 / 1,227 |
| `P478` | `tddy-index-daemon` (deep_module) | `tddy-stdio` | 4,743 / 6,748 |
| `P543` | `tddy-session-tool-client` (deep_module) | `tddy-stdio` | 1,874 / 1,490 |
| `T69` | `tddy-workflow-recipes` (deep_module) | `tddy-stdio` | 8,694 / 7,548 |
| `P456` | `tddy-daemon-kernel` (deep_module) | `tddy-stdio` | 5,670 / 3,987 |
| `P508` | `tddy-sandbox-runner` (deep_module) | `tddy-stdio` | 2,807 / 1,953 |
| `P467` | `tddy-daemon-sandbox` (deep_module) | `tddy-stdio` | 4,592 / 4,177 |
| `P435` | `tddy-cli-sessions` (deep_module) | `tddy-stdio` | 4,800 / 3,204 |
| `P444` | `tddy-coder` (deep_module) | `tddy-stdio` | 6,285 / 8,946 |
| `P566` | `tddy-tools` (deep_module) | `tddy-stdio` | 6,351 / 7,700 |
| `P423` | `tddy-agent-launch` (deep_module) | `tddy-stdio` | 34,711 / 20,399 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n4 of 15
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it; it touches crates other nodes also touch, so it may meet a textual conflict in `allowlist.json` / `guard_test.py` / a `BUILD.bazel` at whichever merges second, resolved by rebase.

## Dependencies

None — no node of the streak delivers anything this PR consumes.

## Draft PR contract

The first push of this PR (commit 2): the rows P553, P563, P478, P543, T69, P456, P508, P467, P435, P444, P566, P423 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-stdio-contract.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 10
**Greenable independently:** yes — depends on no node
**Concurrent with:** the other wave-1 nodes
**Blocks:** nothing

The streak's real dependency edges (`⇐` behaviour need):

```
n1 fs-contract:                 —
n2 git-program-contract:        —
n3 dead-edges:                  —   (standalone)
n4 stdio-contract:              —   (standalone)
n5 metrics-automations-contract: —  (standalone)
n6 fs-lower-crates:             ⇐ n1
n7 git-program-callers:         ⇐ n2
n8 fs-code-restructuring:       ⇐ n1, n6
n9 fs-changeset-crates:         ⇐ n1, n6, n8
n10 fs-agent-backend-crates:    ⇐ n1, n6, n8, n9
n11 fs-workflow-recipes:        ⇐ n1 … n10 (fs stack)
n12 fs-daemon-kernel:           ⇐ n1 … n11 (fs stack)
n13 fs-worktree-service:        ⇐ n1 … n12 (fs stack)
n14 fs-session-activity:        ⇐ n1 … n13 (fs stack)
n15 fs-agent-launch:            ⇐ n1 … n14 (fs stack)
```

Units: stack `fs-contract` — n1 · n6 · n8 · n9 · n10 · n11 · n12 · n13 · n14 · n15 (waves 1 2 3 4 5 6 7 8 9 10); stack `git-program-contract` — n2 · n7 (waves 1 2); standalone n3, n4, n5.
Streak order = waves concatenated, blockers first: wave 1 n1 (9 transitive dependents), n2 (1), n3, n4, n5 (0) · wave 2 n6 (8), n7 (0) · waves 3–10 n8 … n15.
Each fs batch is a behaviour need on the one below it: a batch's crates are called by the next batch's crates, which must pass the `Fs` the lower batch now requires.

## Scope

- [x] Contract/`:api` surface named in § Responsibility (if any), with its `crates.json` row and README first paragraph naming its class (rule 6)
- [x] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

12 allowlist rows stand for edges from the crates above to `tddy-stdio`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

The twelve crates take the endpoint/client from their caller instead of calling `StdioEndpoint::from_duplex` / `from_process_stdio`; the wiring nodes (`tddy-coder-cli`, `tddy-daemon`, `tddy-tools-cli`, …) construct them. `tddy-session-lifecycle`'s row P531 waits for `#1343` and is not cut here.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-stdio-contract.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-stdio-contract.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **Kept rows (orchestrator):** kept: `P553` (`tddy-supervisor`), `P478` (`tddy-index-daemon`), `P508` (`tddy-sandbox-runner`): own programs, cut by the program-whole-parts node. 9 of the 12 planned rows are cut here: `T69`, `P456`, `P423`, `P563`, `P435`, `P444`, `P467`, `P543`, `P566`.
- **Contract part, not `:api`:** `tddy-stdio-contract` (`StdioFraming`, `StdioClient`, `BidiSender`) with `tddy-stdio-testing`, a library for tests that implements it over the codec and engines of `tddy-rpc`. `packages/tddy-stdio/tests/test_framing_interop.rs` holds the two to the same wire.
- **Two seams.** The two socket servers that are objects take the framing in their constructor (`AgentToolSockets::new`, `HostSessionSockets::new`). Code reached through free functions (toolcall relay, tool client, sandbox bridge) reads a framing installed once per process, the idiom `install_room_connector` already uses; without one the call fails naming the missing install. The alternative, a parameter through every launch path, rippled into about 30 crates. `tddy-cli-sessions` and `tddy-coder` use the toolcall relay's installed framing.
- **Who installs:** the `tddy-tools`, `tddy-coder` and `tddy-demo` binaries and `tddy-daemon`'s `runtime::build`. `tddy-session-lifecycle`'s default builders also install it (its row `P531` still allows the edge), so tests that build the service need no change.
- **Fixture test moved:** `execute-tool-stdio-fixture` and `session_tool_stdio_rpc_dispatch.rs` run a real child process, so they are now the wiring-level part `tddy-tools/whole`.
- **`sandbox-runner`'s `StdioSandboxClient` takes the port's client**, so `tddy-daemon-sandbox` can hand it one. `tddy-stdio` implements the port for its own client, so other callers are unchanged.
- **First compile on CI:** `tddy-daemon`, `tddy-daemon-rpc`, `tddy-e2e`, `tddy-session-lifecycle` and `tddy-desktop` are off Bazel. Their call sites and test installs were found by grep and have not been compiled.
- **`Cargo.lock`** was first synced with `cargo metadata --offline` (no build); after the orchestrator's no-cargo rule it was edited by hand and checked against every manifest.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge (9 rows; `P553`, `P478`, `P508` kept, see Decisions)
- [ ] Validate changes
- [ ] Wrap docs
