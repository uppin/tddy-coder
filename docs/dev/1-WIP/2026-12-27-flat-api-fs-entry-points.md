# Changeset: refactor(fs): build DiskFs only at program entry points

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 5 — three large deep modules take the port from their caller (about 500 `DiskFs` uses), four programs get `whole` wiring parts
**Snapshot mode:** full
**PR**: `#1464` · **Branch**: `feature/flat-api/fs-entry-points` · **Title**: `refactor(fs): build DiskFs only at program entry points (#flat-api 9/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-fs-entry-points-initial-discovery.md).

## Affected Packages

- `packages/tddy-fs` — deep_module
- `packages/tddy-git-exec` — deep_module
- `packages/tddy-code-restructuring` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-index-daemon` — deep_module
- `packages/tddy-sandbox-qemu` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-session-sync` — deep_module
- `packages/tddy-supervisor` — deep_module
- `packages/tddy-telegram-control` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-fs-entry-points.txt` — this node's acceptance list

## Summary

Applies the operator's decision for `tddy-fs`: one shared port (`tddy-fs-contract`), with `DiskFs` built only at program entry points. `tddy-daemon-rpc`, `tddy-session-lifecycle` and `tddy-telegram-control` take the port from `tddy-daemon`; the programs that live inside deep modules get wiring parts that build the adapters. Also cuts the two git-program rows of the programs. Cuts 9 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: `tddy-daemon-rpc` and `tddy-session-lifecycle` are over 10,000 lines; this node threads the port and grows them by no net line

## Responsibility

- `packages/tddy-index-daemon/whole`, `packages/tddy-sandbox-runner/whole`, `packages/tddy-supervisor/whole`, `packages/tddy-sandbox-qemu/whole`, `packages/tddy-session-sync/whole`, `packages/tddy-code-restructuring/whole` (or the existing `-cli` crate where there is one) — **wiring parts** that hold each program's `main` and build `DiskFs` / the git program
- Deleting the rows P461, P527, P556, P477, P505, P552, P500, P439, P541 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P461` | `tddy-daemon-rpc` (deep_module) | `tddy-fs` | 25,313 / 48,006 |
| `P527` | `tddy-session-lifecycle` (deep_module) | `tddy-fs` | 19,347 / 53,184 |
| `P556` | `tddy-telegram-control` (deep_module) | `tddy-fs` | 5,970 / 7,606 |
| `P477` | `tddy-index-daemon` (deep_module) | `tddy-fs` | 5,019 / 7,067 |
| `P505` | `tddy-sandbox-runner` (deep_module) | `tddy-fs` | 2,822 / 1,953 |
| `P552` | `tddy-supervisor` (deep_module) | `tddy-fs` | 6,276 / 6,601 |
| `P500` | `tddy-sandbox-qemu` (deep_module) | `tddy-fs` | 424 / 367 |
| `P439` | `tddy-code-restructuring` (deep_module) | `tddy-git-exec` | 41,479 / 44,093 |
| `P541` | `tddy-session-sync` (deep_module) | `tddy-git-exec` | 1,547 / 1,231 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n9 of 9
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. It shares only `allowlist.json`, `guard_test.py` `MAY_STAY`, `crates.json` and `Cargo.lock` lines with other nodes; whichever merges second rebases.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows P461, P527, P556, P477, P505, P552, P500, P439, P541 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-fs-entry-points.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** nothing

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
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after) — superseded: row counts live in `allowlist.json`, not in docs (orchestrator decision, 2026-12-28); the guide gains no count text

## Technical Changes

### State A (Current)

Seven deep modules build `DiskFs` themselves (three libraries, four programs), and `tddy-code-restructuring` / `tddy-session-sync` build the git program for their own binaries. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- The three libraries take `Arc<dyn Fs>` where they built `DiskFs`; `tddy-daemon` passes the one it builds. Their tests use `tddy-fs-testing`.
- Each program's `main` moves to a wiring part (`whole` or its `-cli` crate) that builds `DiskFs` and the git program.
- The rows deleted.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-fs-entry-points.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **Operator decision**: `tddy-fs` keeps one port used across the packages; `tddy-fs-contract` is that port (a contract part of `tddy-fs`, re-exported by it), not moved to an `:api` because libraries and libraries for tests must be able to use it.
- **Absorbs the program-whole-parts node** of tranche 1 (P439, P541).
- **Wave 1 but labelled last**: it is standalone and the orchestrator readies the biggest cuts first; the label order is the readying order.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [x] Validate changes
- [ ] Wrap docs
