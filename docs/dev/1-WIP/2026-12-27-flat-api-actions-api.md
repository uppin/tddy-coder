# Changeset: refactor(actions): give tddy-actions an api of its action and tool vocabulary

**Date**: 2026-12-27
**Status**: ✅ Complete
**Type**: Refactor
**Complexity**: 3 — a new `:api` of about 1,800 lines moved, a library for tests, 5 callers
**Snapshot mode:** full
**PR**: `#1460` · **Branch**: `feature/flat-api/actions-api` · **Title**: `refactor(actions): give tddy-actions an api of its action and tool vocabulary (#flat-api 5/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-actions-api-initial-discovery.md).

## Affected Packages

- `packages/tddy-actions` — deep_module
- `packages/tddy-coding-subagent` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-sandbox-recipes` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-telegram-control` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-actions-api.txt` — this node's acceptance list

## Summary

Gives `tddy-actions` an `:api` of its action and tool vocabulary and its `ToolHost` port, moves its test host builder to a library for tests, and moves the five callers that need only those onto them. The process host, the runtimes and the disk loader stay. Cuts the allowlist rows named under § Responsibility ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist); row counts live in `tools/flat-dependencies/allowlist.json`, not in docs. This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-actions/api` — `:api`: the `spec` types (with `ActionSpec::validate`), `ActionError`, `ActionCatalog`, `SessionManifestFields` / `BuildActionFields` with `into_spec`, the `tool` vocabulary (`ToolDef::parse`, `ToolError`, `RunSection` with `render_argv`, `TemplateParams`, `NetworkSection`, `HostPattern::parse`, `ResolvedTool`, `ExtensionOwner`), the `ToolHost` trait
- `packages/tddy-actions/testing` — **new library for tests** `tddy-actions-testing` (row in `crates.json`, `testonly`): `a_tool_host*` / `AToolHost`, over the `Fs` port instead of `ProcessToolHost`
- Deleting the rows T58, T66, P502, P460, P526 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `T58` | `tddy-coding-subagent` (deep_module) | `tddy-actions` | 1,591 / 2,703 |
| `T66` | `tddy-telegram-control` (deep_module) | `tddy-actions` | 5,970 / 7,606 |
| `P502` | `tddy-sandbox-recipes` (deep_module) | `tddy-actions` | 607 / 928 |
| `P460` | `tddy-daemon-rpc` (deep_module) | `tddy-actions` | 25,313 / 48,006 |
| `P526` | `tddy-session-lifecycle` (deep_module) | `tddy-actions` | 19,347 / 53,184 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n5 of 9
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. It shares only `allowlist.json`, `guard_test.py` `MAY_STAY`, `crates.json` and `Cargo.lock` lines with other nodes; whichever merges second rebases.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows T58, T66, P502, P460, P526 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-actions-api.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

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
- [x] Guide § Metrics / § Allowlist numbers update dropped by orchestrator decision — row counts live in `tools/flat-dependencies/allowlist.json`, not in docs; cut rows are named by id only

## Technical Changes

### State A (Current)

Five crates depend on `tddy-actions` for its types, `ToolHost` and the test host builder. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-actions/api` with the vocabulary; `tddy-actions` re-exports it.
- `tddy-actions/testing` with the host builder.
- The built-in tool YAML stays in the implementation (`tddy_rust_api` has no `compile_data`).
- The five callers switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-actions-api.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **`ToolRegistry` stays in the implementation** this time; its in-memory half moves when the loader port exists.
- **`ToolHost` went to a new contract part, `packages/tddy-actions/contract` (`tddy-actions-contract`), not into the `:api`.** The test host builder is a library for tests, and a library for tests may not depend on an `:api` (the guard's rule) — but it implements `ToolHost`. A contract part (the `tddy-fs-contract` pattern) lets `tddy-actions-testing` implement the port while the `:api` re-exports it, so `tddy_actions::tool::ToolHost` keeps resolving for the callers that stay. Alternatives: keeping the builder in each caller's own tests (duplicating it into `tddy-daemon-rpc` and `tddy-session-lifecycle`, the two biggest suites), or leaving the builder behind the `testing` feature in the implementation (every caller that only needed the vocabulary would keep the implementation edge — exactly the rows this node cuts). `TargetBinary` went with the trait: it is the value `ToolHost::target_output` names.
- **The `:api` carries a hand-declared `api-unit` `rust_test`.** `tddy_rust_api` declares no unit target for an `:api`, and the moved `render_argv` and `network:` tests must keep running; the target mirrors what `tddy_rust_crate` builds for one, and both new parts' unit targets joined the acceptance list.
- **Kept callers' tests switched to `tddy-actions-testing`**: `tddy-agent-launch`, `tddy-daemon` and `tddy-room-testkit` used the builder through the `testing` feature, which is gone with the module; their imports are `tddy_actions_testing::…` now and their rows stay.
- **Kept**: P446 (loader port, built-in YAML), P426 / P441 / P417 (an injected `ToolHost`), P428 / P464 / P537 (an `ActionRunner` port that needs `tddy-task` values and a registry port) — tranche 3.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [x] Validate changes
- [ ] Wrap docs

## Validation Results

### Change Validation (@validate-changes)

**Last Run**: 2026-12-28
**Status**: ✅ Passed

**Summary**:
- Files changed: 137 (15 added, 107 modified, 15 renamed — all `git mv`-equivalent moves into `api/`, `contract/`, `testing/`)
- Test impact: only `use` paths and BUILD/Cargo dep targets changed; no assertion changed (diff-scanned)
- Risk assessment: Low — a mechanical refactor; the guard is the acceptance test and is green
- Stack gate: leak check clean (`origin/master..HEAD` is this PR's six commits only); the two post-code commits are docs-only, so the green-stage scoped runs cover the current tree
- Stack boundary: every diff file maps to a § Responsibility / § Scope item; no parent-owned deletion; no `## Dependencies` symbol implemented here (this node has none)
- Snapshot mode: full (off) — matches the header

**Build validation** (scoped Bazel, this worktree):
- `//tools/flat-dependencies:guard_test`, `:lines_test` — re-run on the current tree: ✅ green
- `//packages/tddy-agent-launch:all`, `//packages/tddy-room-testkit:all`, `//packages/tddy-daemon:all` — built fresh (the kept-row import switches sit outside the acceptance list): ✅ green
- `tddy-actions`, `tddy-coding-subagent`, `tddy-daemon-rpc`, `tddy-sandbox-recipes`, `tddy-session-lifecycle`, `tddy-telegram-control` — every `test` line of `bazel/acceptance/flat-api-actions-api.txt` green (361 targets; green stage, same tree): ✅, except the two host-environment records below

**Known host-environment failures (not this code)**:
- `//packages/tddy-daemon-rpc:nonhermetic-test-orchestrator_reach_acceptance` — spawns the host's `rg`; this host has no ripgrep (`Grep: spawn failed` / ENOENT before any code under change runs). CI is the authority.
- `//packages/tddy-coding-subagent:test-permission_frames_acceptance` — known master race (a permission answer lost when agent-finished arrives first); another session is fixing it.

**Critical issues**: none
**Recommendations**: none

### Test Validation (@validate-tests)

**Last Run**: 2026-12-28
**Status**: ✅ Passed
**Summary**: every changed test differs from master only in `use` paths, module paths, BUILD `deps`/`dev_deps` and Cargo deps; assertions and fixtures unchanged (diff-scanned against the boundary "a test changes only its `use` paths and the targets it depends on").

### Production Readiness (@prod-ready)

**Last Run**: 2026-12-28
**Status**: ✅ Ready
**Summary**: no mock or test-only code in production paths — the opposite: the `testing` feature and its `#[cfg(feature)]` module are gone from `tddy-actions`, replaced by the `testonly` library `tddy-actions-testing`. No new `TODO`/`FIXME`; no `unimplemented!`; no direct stdout/stderr in the moved code; no fallback added.

### Code Quality (@analyze-clean-code)

**Last Run**: 2026-12-28
**Overall Score**: 9/10 ⭐
**Summary**: a dependency-inversion refactor that adds no branching, no duplication (the per-suite host builders it replaces were the duplication); the moved code is byte-identical where the moves are pure (R089–R100 similarity). File-length gate: no production file grown past 500; `test_util.rs` unchanged (560 → 560); two `#![cfg(test)]`-headed test modules and `guard_test.py` (a `py_test`) surface in the gate's count only because its line counter does not skip inner-attribute test modules — no record filed on a miscount.
