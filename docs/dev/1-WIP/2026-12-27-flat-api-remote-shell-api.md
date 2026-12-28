# Changeset: refactor(remote-shell): give tddy-remote-shell an api, a redaction library and its in-memory shell for tests

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — a new `:api`, a redaction library, a library for tests with `InMemoryShell` (about 40 test users), 7 callers
**Snapshot mode:** full
**PR**: `#1461` · **Branch**: `feature/flat-api/remote-shell-api` · **Title**: `refactor(remote-shell): give tddy-remote-shell an api, a redaction library and its in-memory shell for tests (#flat-api 6/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-remote-shell-api-initial-discovery.md).

## Affected Packages

- `packages/tddy-remote-shell` — deep_module
- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-git` — deep_module
- `packages/tddy-host-roster` — deep_module
- `packages/tddy-host-service` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-ssh-key` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-remote-shell-api.txt` — this node's acceptance list

## Summary

Gives `tddy-remote-shell` an `:api` with its port and values, a library for its redaction helpers and one for its in-memory shell, and moves the seven callers that need only those onto them. The transports stay. Cuts the allowlist rows named in § Responsibility ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist); row counts live in `tools/flat-dependencies/allowlist.json`, not in docs. This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-remote-shell/api` — `:api`: the `RemoteShell` trait, `ExecObserver`, `ShellAddress`, `ExecRequest`, `ExecOutput`, `InteractiveCommand`, `InteractiveExit`, `FileMode`, `StreamedExec`, `StreamedExit`, `ShellStdin`, `ShellOutput`, `RemoteShellError`, `UnreachableKind`, `AgentForwarding`, `RemoteCallSink`, `InteractiveCall`, `RemoteCallId` / `Start` / `Report` / `Outcome`, `CoderCredentials`, `CoderWorkspaceRef`, `TDDY_AGENT_LINK` — the port and its values re-exported from the contract part, plus the Coder values
- `packages/tddy-remote-shell/contract` — **contract part** `tddy-remote-shell-contract`: the port trait and the values its signature names, so the testing part may implement it
- `packages/tddy-remote-shell/redact` — **new library part** `tddy-remote-shell-redact`: `command_head`, `scrub_credentials`, `tail`, `STDERR_TAIL_CHARS`
- `packages/tddy-remote-shell/testing` — **new library for tests** `tddy-remote-shell-testing` (`testonly`): `InMemoryShell` and the contract suite, over the contract part (a library for tests may depend on a contract, not on an `:api`)
- Deleting the rows P62, P176, P184, P328, P347, T12, P191 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P62` | `tddy-cli-sessions` (deep_module) | `tddy-remote-shell` | 4,909 / 3,345 |
| `P176` | `tddy-git` (deep_module) | `tddy-remote-shell` | 2,069 / 1,539 |
| `P184` | `tddy-host-roster` (deep_module) | `tddy-remote-shell` | 2,716 / 2,441 |
| `P328` | `tddy-session-split` (deep_module) | `tddy-remote-shell` | 4,139 / 2,402 |
| `P347` | `tddy-ssh-key` (deep_module) | `tddy-remote-shell` | 973 / 145 |
| `T12` | `tddy-daemon-rpc` (deep_module) | `tddy-remote-shell` | 25,313 / 48,006 |
| `P191` | `tddy-host-service` (deep_module) | `tddy-remote-shell` | 11,591 / 8,350 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n6 of 9
**Unit:** stack credentials-values — position 2 of 3 (n3 · **n6** · n8)
**Base:** `feature/flat-api/credentials-values`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** it compiles against what n3 moves into an api

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` credentials-values (`feature/flat-api/credentials-values`) | its `:api` values — rows P99, P224, T18 cut | this PR's api and callers name them | change n3's api, re-add a row it cut, or edit its crates beyond call sites |

## Draft PR contract

The first push of this PR (commit 2): the rows P62, P176, P184, P328, P347, T12, P191 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-remote-shell-api.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once n3 is green: its api names their values
**Blocks:** n8

The streak's real dependency edges (`⇐` behaviour need):

```
n1 service-interface:   —   (standalone)
n2 task-values:         —   (standalone)
n3 credentials-values:  —
n4 session-store-api:   —
n5 actions-api:         —   (standalone)
n6 remote-shell-api:    ⇐ n3   (CoderCredentials holds SecretString)
n7 github-api:          ⇐ n4   (its traits return WorkflowError)
n8 ssh-key-api:         ⇐ n6   (KeyRefusal holds ShellAddress), n3
n9 fs-entry-points:     —   (standalone)
```

Units: stack `credentials-values` — n3 · n6 · n8 (waves 1 2 3); stack `session-store-api` — n4 · n7 (waves 1 2); standalone n1, n2, n5, n9.
Streak order: wave 1 n1, n2 (the orchestrator's biggest-cut-first readying order), n3 (2 transitive dependents), n4 (1), n5, n9 (0) · wave 2 n6, n7 · wave 3 n8. n9 is labelled last (see `## Decisions`).

## Scope

- [x] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6)
- [x] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist — not updated: row counts live in `tools/flat-dependencies/allowlist.json`, not in docs (orchestrator decision, 2026-12-28; recorded in the PR's `## Decisions`)
- [x] The kept-row callers whose suites stood on the removed `test-support` feature move their tests onto the testing part (`tddy-remote-shell-testing`): `tddy-agent-launch`, `tddy-spawn`, `tddy-tool-engine`, `tddy-worktree-service` (tests only; their rows P21, P344, P368, P407 stay for tranche 3), with their touched targets added to this node's acceptance list

## Technical Changes

### State A (Current)

Seven crates depend on `tddy-remote-shell` for its trait, values, `CoderCredentials` (which holds `SecretString`) and `InMemoryShell` in tests. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-remote-shell/api` (`SecretString` from n3's credentials api; tokio `io-util`); `tddy-remote-shell` re-exports it.
- `redact` library part.
- `testing` part for `InMemoryShell`.
- The seven callers switch deps and paths.
- The kept-row callers whose suites stood on the removed `test-support` feature switch their tests to `tddy-remote-shell-testing` (production code and `use` paths of the port unchanged): `tddy-agent-launch` (P21), `tddy-spawn` (P344), `tddy-tool-engine` (P368), `tddy-worktree-service` (P407). Their `Cargo.toml` drops the `test-support` dependency, their BUILD `dev_deps` gain the testing part, and every changed file is a test module or a test suite.

## Validation Results

### Change Validation (@validate-changes)

**Last Run**: 2026-12-28
**Status**: ✅ Passed (with recorded host gaps)

**Summary**:
- Files changed: 134 (+ the four kept-row callers' tests, 91 `.rs` files in all)
- Test impact: the acceptance list's 224 test targets plus the 22 kept-row targets this node touched; the guard is the acceptance test and is green
- Risk assessment: Low — every production change is a `use`-path rewrite or a dependency-list edit; no behaviour change

**Findings (fixed in this stage)**:
- The four kept-row callers were missing from this changeset's Delta, Scope and the acceptance list, although this PR moved their tests onto the testing part — recorded under Scope and Delta, and their touched targets added to `bazel/acceptance/flat-api-remote-shell-api.txt` (validation finding, fixed)
- File-length gate (step 3.5): no file this PR touched crossed the 500-production-line budget; seven were already at or over it and were not grown — recorded in the `packages/*/docs/code-issues/` `oversized-file-*` records (three new, four re-measured)

**Known red / host gaps (not this PR's code)**:
- `//packages/tddy-daemon-rpc:nonhermetic-test-orchestrator_reach_acceptance` — fails on this host only because `rg` (ripgrep) is not installed (`Grep: spawn failed`); compiled, not run; CI is the authority (orchestrator, 2026-12-28)
- The three seatbelt suites (`in_jail_conversation`, `sandboxed_codebase_seatbelt`, `workspace_tool_sandbox_seatbelt`) are macOS-only: compiled on Linux, not run
- `//packages/tddy-coding-subagent:test-permission_frames_acceptance` (a known master race, another session is fixing it) is not on this node's acceptance list; nothing here runs it

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-remote-shell-api.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **On n3**: `CoderCredentials` holds `SecretString`, which n3 moves into the credentials api.
- **The in-memory shell** (settled): a library for tests may depend on libraries and contracts only (guard), so an `InMemoryShell` that implements an `:api` trait cannot be one. The port trait and the values its signature names moved into a **contract part** (`tddy-remote-shell/contract`, class `contract`, as `tddy-fs-contract`), re-exported through the `:api`; the testing part (`tddy-remote-shell-testing`, `testonly`) implements the contract and holds `InMemoryShell` and the contract suite. The recorded-call values (`RemoteCallSink`, `InteractiveCall`, `RemoteCallId`/`Start`/`Report`/`Outcome`) are the contract's too — the trait's `interactive_call` names them — and the recording shell stays in the implementation.
- **Row counts live in `allowlist.json`, not in docs** (orchestrator decision, 2026-12-28): no row-count text is added to the guide, the changeset, package docs or the PR body; the rows this PR cuts are named by id (`P62`, `P176`, `P184`, `P328`, `P347`, `T12`, `P191`), and the allowlist and `guard_test.py`'s `MAY_STAY` are the source of truth.
- **Kept**: P21 (`ShellFactory`), P368, P407, P344 (`ChildRunner`), P299 (tests move to a wiring package) — tranche 3.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [x] Validate changes
- [x] Wrap docs
