# Changeset: refactor(ssh-key): give tddy-ssh-key an api of its key values and the key-settling port

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — a new `:api` of about 500 lines, a login-run library, 10 callers
**Snapshot mode:** full
**PR**: `#1463` · **Branch**: `feature/flat-api/ssh-key-api` · **Title**: `refactor(ssh-key): give tddy-ssh-key an api of its key values and the key-settling port (#flat-api 8/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-ssh-key-api-initial-discovery.md).

## Affected Packages

- `packages/tddy-core` — deep_module
- `packages/tddy-ssh-key` — deep_module
- `packages/tddy-accounts` — deep_module
- `packages/tddy-daemon-auth` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-host-service` — deep_module
- `packages/tddy-screen-sharing` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-tools` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-ssh-key-api.txt` — this node's acceptance list

## Summary

Gives `tddy-ssh-key` an `:api` of its key values and a `KeySettler` port, and a library for the login-run command line, and moves the ten callers that need only those onto them. `SettlingGitKeyGate` moves to `tddy-daemon`, which builds it. Cuts 10 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-ssh-key/api` — `:api`: `SshDestination` (with `of_git_url`), `KeySite`, `KeyLoading`, `GitKey`, `KeyRefusal`, `KeyLifetime`, `Passphrase`, `AskpassOutcome`, `PromptWait`, `KeyOperation`, `PromptContext`, `PassphraseRequest`, `OperatorPassphrase`, `KeyPrompting`, `MAX_PASSPHRASE_TRIES`, the new trait `KeySettler`
- `packages/tddy-ssh-key/login-run` — **new library part**: `target_login_run` and the shell quoting it needs (`shell_single_quote`, moved from `tddy-core`)
- Deleting the rows P3, P110, P149, P194, P239, P309, P381, P409, T6, P346 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P3` | `tddy-accounts` (deep_module) | `tddy-ssh-key` | 2,362 / 3,839 |
| `P110` | `tddy-daemon-kernel` (deep_module) | `tddy-ssh-key` | 5,628 / 4,029 |
| `P149` | `tddy-daemon-rpc` (deep_module) | `tddy-ssh-key` | 25,313 / 48,006 |
| `P194` | `tddy-host-service` (deep_module) | `tddy-ssh-key` | 11,591 / 8,350 |
| `P239` | `tddy-screen-sharing` (deep_module) | `tddy-ssh-key` | 2,895 / 2,408 |
| `P309` | `tddy-session-lifecycle` (deep_module) | `tddy-ssh-key` | 19,347 / 53,184 |
| `P381` | `tddy-tools` (deep_module) | `tddy-ssh-key` | 6,819 / 7,986 |
| `P409` | `tddy-worktree-service` (deep_module) | `tddy-ssh-key` | 6,081 / 7,994 |
| `T6` | `tddy-daemon-auth` (deep_module) | `tddy-ssh-key` | 1,526 / 5,045 |
| `P346` | `tddy-ssh-key` (deep_module) | `tddy-core` | 973 / 145 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n8 of 9
**Unit:** stack credentials-values — position 3 of 3 (n3 · n6 · **n8**)
**Base:** `feature/flat-api/remote-shell-api`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** it compiles against what n3, n6 moves into an api

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3` credentials-values (`feature/flat-api/credentials-values`) | its `:api` values — rows P99, P224, T18 cut | this PR's api and callers name them | change n3's api, re-add a row it cut, or edit its crates beyond call sites |
| `n6` remote-shell-api (`feature/flat-api/remote-shell-api`) | its `:api` values — rows P62, P176, P184, P328, P347, T12, P191 cut | this PR's api and callers name them | change n6's api, re-add a row it cut, or edit its crates beyond call sites |

## Draft PR contract

The first push of this PR (commit 2): the rows P3, P110, P149, P194, P239, P309, P381, P409, T6, P346 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-ssh-key-api.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** once n3, n6 is green: its api names their values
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

- [x] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6) — `api/` (an `:api` needs no row) and `login-run/` (row `tddy-ssh-key/login-run`, class `library`, README)
- [x] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers — nothing to update: the guide copies no counts (§ The rows themselves are the record), and the orchestrator's 2026-12-28 no-row-counts rule forbids writing row totals anywhere. The cut rows are named by id here and in the PR.

## Technical Changes

### State A (Current)

Ten edges stand: nine callers use the key values, and `tddy-ssh-key` itself uses `tddy-core` for shell quoting. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-ssh-key/api` (`ShellAddress` from n6's remote-shell api; `KeyRefusal::status` through `tddy-rpc`); `tddy-ssh-key` re-exports it.
- `login-run` library part; `tddy-core` re-exports the quoting.
- `SettlingGitKeyGate` moves from `tddy-daemon-rpc` to `tddy-daemon`, with its test.
- The callers switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-ssh-key-api.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **On n6** for `ShellAddress` and the shell port.
- **Kept**: P31 (`tddy-agent-launch` settles keys: the `KeySettler` port is filled by `tddy-daemon`, and about nine of its test files move) — tranche 3.
- **SettlingGitKeyGate lands in `tddy-daemon`'s `runtime/mount_host`** (beside the code that builds it), re-exported from the crate root for its acceptance suite — not as a new top-level module, so `tests/unbundle_endpoint.rs`'s endpoint-module list is untouched. Its suite moved with its `use` path only. The suites that spawn `tddy-askpass` are now agent-launch's and the daemon's, so `askpass_helper_shipping`'s package list, the root `e2e-root-files` and the acceptance lists (`daemon-rpc.txt`, `flat-api-actions-api.txt`, `flat-api-remote-shell-api.txt`, this node's) name `tddy-daemon`.
- **tddy-agent-launch's dead re-export of `key_settle`/`target_git_key` deleted** — no consumer anywhere, and the modules are private in the implementation now. The crate keeps the implementation (P31).
- **`KeySettler` is published, not yet filled**: the port lives in the `:api`; the loader fills it in tranche 3 (P31), whose callers hold it instead of the implementation.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
