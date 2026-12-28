# Changeset: refactor(github): give tddy-github an api of its pull-request values and a session-token library

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — a new `:api` of about 850 lines, a session-token library part of about 500 lines, 11 callers
**Snapshot mode:** full
**PR**: `#1462` · **Branch**: `feature/flat-api/github-api` · **Title**: `refactor(github): give tddy-github an api of its pull-request values and a session-token library (#flat-api 7/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-github-api-initial-discovery.md).

## Affected Packages

- `packages/tddy-github` — deep_module
- `packages/tddy-app-debug` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-github-inbox` — deep_module
- `packages/tddy-session-activity` — deep_module
- `packages/tddy-session-agents` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-session-tool-client` — deep_module
- `packages/tddy-telegram` — deep_module
- `packages/tddy-work-queue` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-github-api.txt` — this node's acceptance list

## Summary

Gives `tddy-github` an `:api` of its pull-request, stack and trunk-feed values and traits, and a library part for the session token, and moves the eleven callers that need only those onto them. The REST client, the `gh` calls and the auth service stay. Cuts 11 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-github/api` — `:api`: `GitHubOAuthProvider` and the device-login types, the pull-request values (`PrRef`, `PrState`, `PrView`, `PrDetail`, …), `GithubPrApi`, `GithubPrInsightApi`, `GithubStack`, `StackPull`, `GithubStackApi`, `ConditionalRead`, `ConditionalAnswer`, `RateLimit`, `GithubReadError`, `RepoSlug` (with `from_remote_url`), `TrunkCommit`, `Conditional`, `TrunkFeed`, `GhApi`, `GhApiOutput`, `TrunkReadError`, `TokenSource`, `LoginAdmission`, the constants, and the pure parsers as constructors of their values
- `packages/tddy-github/session-token` — **new library part** `tddy-github-session-token`: the session-token signer, verifier, claims, lifetimes, `TokenKind`, `TokenPrincipal`, `GitHubUser`
- Deleting the rows P41, P108, P180, P251, P263, P325, P338, P350, P393, P401, P404 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P41` | `tddy-app-debug` (deep_module) | `tddy-github` | 2,334 / 1,524 |
| `P108` | `tddy-daemon-kernel` (deep_module) | `tddy-github` | 5,628 / 4,029 |
| `P180` | `tddy-github-inbox` (deep_module) | `tddy-github` | 1,235 / 845 |
| `P251` | `tddy-session-activity` (deep_module) | `tddy-github` | 11,626 / 15,764 |
| `P263` | `tddy-session-agents` (deep_module) | `tddy-github` | 7,306 / 3,627 |
| `P325` | `tddy-session-split` (deep_module) | `tddy-github` | 4,139 / 2,402 |
| `P338` | `tddy-session-tool-client` (deep_module) | `tddy-github` | 1,842 / 1,511 |
| `P350` | `tddy-telegram` (deep_module) | `tddy-github` | 972 / 575 |
| `P393` | `tddy-work-queue` (deep_module) | `tddy-github` | 5,452 / 5,153 |
| `P401` | `tddy-workflow-recipes` (deep_module) | `tddy-github` | 8,723 / 8,182 |
| `P404` | `tddy-worktree-service` (deep_module) | `tddy-github` | 6,081 / 7,994 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n7 of 9
**Unit:** stack session-store-api — position 2 of 2 (n4 · **n7**)
**Base:** `feature/flat-api/session-store-api`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** it compiles against what n4 moves into an api

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` session-store-api (`feature/flat-api/session-store-api`) | its `:api` values — rows P416, P546, P572, P580, P432, P490, P449 cut | this PR's api and callers name them | change n4's api, re-add a row it cut, or edit its crates beyond call sites |

## Draft PR contract

The first push of this PR (commit 2): the rows P41, P108, P180, P251, P263, P325, P338, P350, P393, P401, P404 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-github-api.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once n4 is green: its api names their values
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
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after) — superseded by the orchestrator's no-row-counts rule (2026-12-28): row totals stay out of docs and the PR body, and the cut rows are named by id only; `allowlist.json` and `MAY_STAY` are the source of truth

## Technical Changes

### State A (Current)

Eleven crates depend on `tddy-github` for its values, traits, parsers or the session token; the traits return `WorkflowError` from `tddy-core`. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-github/api` (needs `WorkflowError` from n4's session-store api); `tddy-github` re-exports it.
- `session-token` library part.
- `TrunkPoller` moves into `tddy-session-activity`; `github_pr.rs` of `tddy-workflow-recipes` moves to `tddy-tools`, its only user.
- The eleven callers switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-github-api.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Green stage (2026-12-28, decided by the implementer; no approval gates)**:
  - **`LoginAdmission` moved into the api** with the provider and device-login types, as § Responsibility lists: `tddy-rpc` is a library, which an interface may depend on. Its users (`tddy-daemon-auth`, the wiring) keep the old paths through the implementation's re-exports.
  - **`tddy-telegram`'s `complete_telegram_link_via_stub_exchange` takes `&impl GitHubOAuthProvider`** rather than the concrete stub: the stub stays in the implementation, and the function's only production content is the exchange-plus-store flow the trait names. Its unit test drives a scripted provider of its own (the assertions unchanged); the daemon's stub provider stays covered by `tddy-telegram-control`'s kept test edge (T41).
  - **The tests of the two moved pieces moved with them**: `tddy-github`'s `tests/trunk_feed.rs` (the poller's) to `tddy-session-activity`, `tests/github_pr_acceptance.rs` (the PR helpers') to `tddy-tools`, and `tddy-workflow-recipes`' `github_rest_call_carries_the_session_hosts_token.rs` (it drives the real client) to `tddy-github`, which gained `tddy-stdio-testing` as a dev dependency for it. `bazel/acceptance/flat-api-github-api.txt` follows them, and gains the session-token unit suite.
  - **`tddy-github`'s `git_plumbing_shape` test follows `github_pr` to `tddy-tools`**: it pins which crate publishes the moved modules, so it now asserts `tddy-tools` publishes `github_pr` and `tddy-github` still publishes `github_rest_common` and `pr_api` (a new assertion, `tddy_tools_owns_the_github_pr_helpers`, keeps the same guard on the new owner).
- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **On n4** for `WorkflowError`.
- **The session token is a library**: stateless crypto and claims with no I/O, used by about ten crates — a new library part, recorded because it is a new classification.
- **Kept**: P17, P135, P293, T48 (`GithubUserLookup` / readers / clients ports), P103, P79, T41 (the auth service's assembly moves to wiring) — tranche 3.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
