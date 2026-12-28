# Changeset: refactor(credentials): move the credential values into its api

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 2 — values move into an existing `api/`, 3 callers
**Snapshot mode:** full
**PR**: `#1458` · **Branch**: `feature/flat-api/credentials-values` · **Title**: `refactor(credentials): move the credential values into its api (#flat-api 3/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-credentials-values-initial-discovery.md).

## Affected Packages

- `packages/tddy-credentials` — deep_module
- `packages/tddy-credential-sync` — deep_module
- `packages/tddy-host-service` — deep_module
- `packages/tddy-remote-shell` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-credentials-values.txt` — this node's acceptance list

## Summary

Moves the credential values of `tddy-credentials` into its existing `:api` and moves the three callers that need only them onto it. The vaults, the throttle and the store stay. Cuts 3 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-credentials/api` (exists; gains): `SecretString`, `SecretBytes`, `CredentialRecord`, `Tombstone`, `VaultEntry`, `FIRST_VERSION`, `VaultState`, `VaultError`, `UnlockKey` (its wire form; the slot opening stays a function of the vault), `Retained`, `Reset`, `Throttled`, `ThrottleStopped`, `Clock`, `PENDING_LOGIN_LIFETIME`, `MAX_PASSPHRASE_CHARS`, `FREE_WRONG_PASSPHRASES`
- Deleting the rows P99, P224, T18 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P99` | `tddy-credential-sync` (deep_module) | `tddy-credentials` | 644 / 907 |
| `P224` | `tddy-remote-shell` (deep_module) | `tddy-credentials` | 2,229 / 2,234 |
| `T18` | `tddy-host-service` (deep_module) | `tddy-credentials` | 11,591 / 8,350 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n3 of 9
**Unit:** stack credentials-values — position 1 of 3 (**n3** · n6 · n8)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its values are what the nodes above it consume

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows P99, P224, T18 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-credentials-values.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** n6, n8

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

- [x] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6) — the values joined the existing `api/` target of `tddy-credentials`; no new crate or part, so no new row
- [x] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

`api/` holds only `ProviderId` and `AccountId`; `tddy-credential-sync`, `tddy-remote-shell` and the tests of `tddy-host-service` depend on the implementation for `SecretString` and the record values. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- The values move into `api/` (`serde`, `thiserror`, `zeroize`, `subtle`); `tddy-credentials` re-exports them.
- Key bytes stay private behind `UnlockKey`'s own methods.
- The three callers switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-credentials-values.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **Values only**: P1, P11, P101, P129, P178, P235, P287 need `Vaults` / `OpenVault` / `PassphraseThrottle` ports and moved tests — tranche 3.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge (guard_test and lines_test green; every `test` line of this node's acceptance list green)
- [x] Validate changes
- [ ] Wrap docs

## Validation Results

### Change Validation (@validate-changes)

**Last Run**: 2026-12-28
**Status**: ✅ Passed

- Stack gate: leak check clean (`origin/master..HEAD` is this PR's six commits only); the branch stays on its pushed base (a rebase onto master would need a force-push and rewrite the stack — orchestrator decision, recorded in the PR).
- Scoped Bazel builds green: `tddy-credentials` (+ `:api`), `tddy-credential-sync`, `tddy-remote-shell`, `tddy-host-service`.
- All 45 `test` targets of `bazel/acceptance/flat-api-credentials-values.txt` green (guard_test + lines_test included); `bazel-lint.sh` clean on all five; `rustfmt --check` clean on every changed `.rs` file.
- Snapshot mode: full (off) — matches the changeset header; the diff is all Rust/Bazel/docs.
- File-length gate (step 3.5): no file this PR touched grew; `engine.rs` 529→529, `sessions.rs` 530→500, `vault.rs` 603→542, `guard_test.py` 1015→1012 (a test file).
- Risk: low — the refactor is mechanical (values move, `use` paths and BUILD/Cargo deps switch); every existing test kept its assertions.

**Recommendations**: none open.
