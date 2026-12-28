# Changeset: refactor(session-store): give tddy-session-store an api of its errors, paths and action values

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3 — a new `:api`, session-dir creators move to `tddy-changeset`, 7 callers, `tddy-core` re-exports
**Snapshot mode:** full
**PR**: `#1459` · **Branch**: `feature/flat-api/session-store-api` · **Title**: `refactor(session-store): give tddy-session-store an api of its errors, paths and action values (#flat-api 4/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-session-store-api-initial-discovery.md).

## Affected Packages

- `packages/tddy-session-store` — deep_module
- `packages/tddy-agent-backend` — deep_module
- `packages/tddy-changeset` — deep_module
- `packages/tddy-core` — deep_module
- `packages/tddy-presenter` — deep_module
- `packages/tddy-session-worktree` — deep_module
- `packages/tddy-workflow-engine` — deep_module
- `packages/tddy-zed-extensions` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-session-store-api.txt` — this node's acceptance list

## Summary

Gives `tddy-session-store` an `:api` with its errors, path layout and session-action values, moves the session-directory creators to `tddy-changeset`, and moves the seven callers that need only those onto them. `tddy-core` re-exports the api, so `tddy_core::output::*` paths hold. Cuts 7 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- [`2026-09-23-three-carved-crates-dev-depend-back-on-tddy-core.md`](../todo/2026-09-23-three-carved-crates-dev-depend-back-on-tddy-core.md) — unrelated: checked, its rows are not cut here

## Responsibility

- `packages/tddy-session-store/api` — `:api`: `BackendError`, `WorkflowError`, `ParseError`, `SESSIONS_SUBDIR`, `default_tddy_data_dir(_for)`, `slugify_directory_name`, `plan_artifacts_root`, `ActionManifest`, `ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `SessionActionsError`, `TestSummary`
- Deleting the rows P416, P546, P572, P580, P432, P490, P449 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P416` | `tddy-agent-backend` (deep_module) | `tddy-session-store` | 8,719 / 6,152 |
| `P546` | `tddy-session-worktree` (deep_module) | `tddy-session-store` | 1,185 / 2,751 |
| `P572` | `tddy-workflow-engine` (deep_module) | `tddy-session-store` | 1,454 / 1,198 |
| `P580` | `tddy-zed-extensions` (deep_module) | `tddy-session-store` | 3,498 / 3,499 |
| `P432` | `tddy-changeset` (deep_module) | `tddy-session-store` | 4,187 / 4,333 |
| `P490` | `tddy-presenter` (deep_module) | `tddy-session-store` | 3,776 / 1,384 |
| `P449` | `tddy-core` (deep_module) | `tddy-session-store` | 28 / 720 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n4 of 9
**Unit:** stack session-store-api — position 1 of 2 (**n4** · n7)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its values are what the nodes above it consume

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows P416, P546, P572, P580, P432, P490, P449 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-session-store-api.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** n7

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

- [x] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6) — `tddy-session-store/api` is an `:api` target, not a crate or a part, so no `crates.json` row and no README (rule 6 names packages and parts)
- [x] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

Seven crates depend on `tddy-session-store` for its error types, `SESSIONS_SUBDIR`, `default_tddy_data_dir` and `create_session_dir_*_on`. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-session-store/api` with the values (`tddy-workflow`, `thiserror`); `tddy-session-store` re-exports it.
- `create_session_dir_{in,under,with_id}_on` move to `tddy-changeset` (a path join and `create_dir_all` through the `Fs` port).
- `tddy-core` re-exports the api and changeset's creators.
- The seven callers switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-session-store-api.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **`WorkflowError` goes to the session-store api**, which owns it (guide rule 4), not down into `tddy-workflow`; `tddy-github`'s api (n7) depends on this api for it.
- **Kept**: P521 (needs an `ActionDiscovery` port), P514 (needs a `SessionActionEngine` port) — tranche 3. `session_actions` does not move into `tddy-session-actions` (that would add an edge to `tddy-actions`).
- **Green decisions** (agent, no approval gate, 2026-12-28):
  - `tddy-session-store` does **not** re-export the moved session-directory creators: that would be a deep→deep edge (`tddy-session-store` → `tddy-changeset`) no row may hold, and a new row is forbidden. The old `tddy_core::output::create_session_dir_*` paths hold through the `tddy-core` facade; `tddy_session_store::output::create_session_dir_*` ceases (its only users switched here).
  - `classify_session_actions_exit_code` moved to the api beside `SessionActionsError`: a pure mapping on the error, and the CLI exit-code contract travels with it.
  - `tddy-session-store`'s `tests/fs_port.rs` builds its session directory through the port directly (named helper, same layout) instead of the moved creator, and the creator's layout test moved with it to `tddy-changeset::session_dir` — keeping the crate's tests off a `tddy-changeset` dev-dependency, which would be a new test-only row.
  - The callers' `Cargo.toml` keep naming `tddy-session-store`: the `:api` has no Cargo package of its own, Bazel wires `api:api`, and the path dep creates no Bazel edge — the pattern `tddy-credential-sync`'s api already uses.
  - `tddy-core`'s test data drops the `tddy-session-store-cargo-files` label (a test-only edge to the implementation the deleted row no longer permits); the architecture tests read the manifests through the root `workspace-cargo-files` group they already carry.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
