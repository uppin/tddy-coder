# Changeset: refactor(sandbox): give tddy-sandbox an api of its plan values and a library of its pure rules

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3
**Snapshot mode:** full
**PR**: `#1473` · **Branch**: `feature/flat-ports/sandbox-values` · **Title**: `refactor(sandbox): give tddy-sandbox an api of its plan values and a library of its pure rules (#flat-ports 3/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-sandbox-values-initial-discovery.md).

## Affected Packages

- `packages/tddy-sandbox` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-sandbox-qemu` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-session-tool-client` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-sandbox-values.txt` — this node's acceptance list

## Summary

Gives `tddy-sandbox` an `:api` of its plan and spec values and a library of its pure rules, and moves the six callers that need only those onto them. Materialising, logging and context-directory I/O stay (n11 puts them behind ports). Cuts 6 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-sandbox/api` — **new `:api`**: `builder.rs` (plan, specs, `SandboxBuilder`), `network.rs`, `error.rs`, `ContextEntry`, `Manifest`, `Reach`, `Link`, the log-name constants
- `packages/tddy-sandbox/rules` — **new library part** `tddy-sandbox-rules`: `sha256_hex`, glob and path matching, `allow_listed_link`, the preamble text, `egress_log_path`, `diff_manifests`, `system_baseline_reads`, `session_id_from(lookup)` and the IPC socket-path function made pure
- Deleting the rows T62, P455, P501, P535, P530, P542 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `T62` | `tddy-daemon-rpc` (deep_module) | `tddy-sandbox` | 25,313 / 48,006 |
| `P455` | `tddy-daemon-kernel` (deep_module) | `tddy-sandbox` | 5,628 / 4,029 |
| `P501` | `tddy-sandbox-qemu` (deep_module) | `tddy-sandbox` | 424 / 367 |
| `P535` | `tddy-session-split` (deep_module) | `tddy-sandbox` | 4,139 / 2,402 |
| `P530` | `tddy-session-lifecycle` (deep_module) | `tddy-sandbox` | 19,347 / 53,184 |
| `P542` | `tddy-session-tool-client` (deep_module) | `tddy-sandbox` | 1,842 / 1,511 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p3 of 16
**Unit:** stack `sandbox` — position 1 of 2 (**p3** · p11)
**Base:** `master`
**Snapshot mode:** full
**Why stacked:** its values are what the nodes above it consume

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

None: this node depends on no other node.

## Draft PR contract

Commit 2: the rows T62, P455, P501, P535, P530, P542 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-sandbox-values.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** p11

The streak's dependency edges (`⇐` behaviour need; flat-api nodes are tranche 2, in flight):

```
p1 task-port:               ⇐ flat-api flat-api n2
p2 kernel-config:           —
p3 sandbox-values:          —
p4 build-contract:          ⇐ flat-api flat-api n5
p5 changeset-format:        ⇐ flat-api flat-api n7, top of stack session-store-api
p6 discovery-vocabulary:    —
p7 specs-files:             —
p8 activity-leaf:           ⇐ flat-api flat-api n1
p9 task-jobs:               ⇐ p1, flat-api flat-api n2
p10 kernel-users:           ⇐ p2
p11 sandbox-ports:          ⇐ p3
p12 build-engine-port:      ⇐ p4, flat-api flat-api n5
p13 changeset-store-port:   ⇐ p5, flat-api flat-api n7, top of stack session-store-api
p14 discovery-ports:        ⇐ p6
p15 task-terminals:         ⇐ p1, p9, flat-api flat-api n2
p16 kernel-peers:           ⇐ p2, p10
```

Units: stack `task` — p1 · p9 · p15 on `feature/flat-api/task-values`; stack `kernel` — p2 · p10 · p16 on `master`; stack `sandbox` — p3 · p11 on `master`; stack `build` — p4 · p12 on `feature/flat-api/actions-api`; stack `changeset` — p5 · p13 on `feature/flat-api/github-api`; stack `discovery` — p6 · p14 on `master`; standalone p7; stack `activity` — p8 on `feature/flat-api/service-interface`.
Streak order: wave 1 p1–p8 (blockers first), wave 2 p9–p14, wave 3 p15–p16. `[G]` shares the lane cap of 2 with flat-api, whose nodes keep priority; p2's stack waits for flat-api n1 on master (see `## Decisions`).

## Scope

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Six crates depend on the sandbox implementation for its values, its error type and pure helpers. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-sandbox/api` and `tddy-sandbox/rules`; `tddy-sandbox` re-exports both.
- `SandboxSpec::short_ipc_socket_path` and `session_id_from_env` become pure functions taking a lookup.
- The callers switch; `tddy-daemon-rpc`'s four tests (T62) read the egress log through the rules library.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-sandbox-values.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **`SandboxHandle` stays in the implementation** (it wraps `std::process::Child`).
- **Standalone of everything else**: sandbox depends only on the fs and git-exec contracts.
- **`SandboxHandle` went down into `tddy-sandbox-rules`, not up into the `:api`** (green, this PR): the changeset's note said it stays in the implementation, but the P501 cut needs the type *and* its `new` reachable from `tddy-sandbox-qemu` without the implementation — qemu constructs the handle around the child it spawns itself. An interface holding a live child handle is not the repo's shape (the `tddy-task` plan puts handles in a handle library, the interface re-exporting), and a `rules → api` edge is forbidden, so the type went down into the library below the interface, which re-exports it: callers reach it as `tddy_sandbox::api::SandboxHandle`, the implementation and every other caller keep `tddy_sandbox::SandboxHandle`. Alternatives: leaving it in `src/` (the row stays — no cut), or a `tddy-sandbox` `handle` part (an unplanned part for one type).
- **The context value types (`ContextEntry`, `ContextManifest`, `ContextLink`, `ContextReach`) live in `tddy-sandbox-rules` and the `:api` re-exports them** (green, this PR): § Responsibility put them in the api, but `diff_manifests`, `allow_listed_link` and the matching rule — the api's planned neighbours — need them, and a library may not depend on an interface (the guard's rule). `api → rules` is the allowed direction, so the types went down and the interface re-exports; `ContextReach` gains the `of` constructor the implementation's walk assembles it with. `ReadSpec`/`ReadKind`/`ReadReason` went down with them for the same reason (`system_baseline_reads` constructs them); `tddy_sandbox::builder::ReadSpec` keeps resolving through the builder module's re-export.
- **The egress-log reading stayed in the implementation** (green, this PR): the Delta line "tddy-daemon-rpc's four tests read the egress log through the rules library" is taken as the Responsibility list reads — `egress_log_path` is the rule; `format_egress_logs_on`/`append_line_on` read files and a library reads no files (`tddy-users-file`'s note is the precedent), and the diagnostics are host effects p11's `SandboxLog` port takes. The one suite that reads them (`in_jail_conversation_acceptance`) moved to `tddy-daemon-rpc/whole/wiring-tests` with the implementation dep, the seatbelt capability and the staged runner — the M-kind move the changeset plans; the other three suites stay on the `:api`.
- **`SandboxSpec::short_ipc_socket_path` takes the temp dir as a lookup** (per the Delta): the pure function in the `:api` derives the FNV-64 name; `short_ipc_socket_path_on` in the implementation is the lookup resolved through the filesystem port (canonicalize, falling back to the raw temp dir as before). The non-row callers (`tddy-agent-launch`, `tddy-daemon-sandbox`, `tddy-sandbox-app`, `tddy-tools-cli`'s tests) got the mechanical rename; `tddy-session-lifecycle`'s and `tddy-session-tool-client`'s tests pass a named `temp_dir_lookup` helper.
- **`session_id_from(lookup)` replaces `session_id_from_env`** on the `:api`; the env lookup stays as the implementation's `session_id_from_env` (`tddy-sandbox-runner`'s rows are p11's), and `tddy-session-tool-client` re-exports the pure function — `tddy-discovery`'s roster seed passes the env lookup at its call site.
- **`tddy-sandbox/api` joined `FLAT_DEPENDENCY_PACKAGES`**: the guard cannot see behind an api subpackage it is not told about, and the api's `api-cargo-files` filegroup is an input of the deep module's own target.
- **Verification run notes** (host-only, recorded not re-run to green): `orchestrator_reach_acceptance` needs `BAZEL_RUN_PASS=PATH --config=host-tools` on this host — `rg` is not in `bazel-run.sh`'s clean PATH; `session_room_acceptance` needed `--test_env=LIVEKIT_TESTKIT_WS_URL` after a testkit port collision (the orchestrator's shared server); `run-ci-script-checks.sh` (master #1504) is not on this branch's base, so the manual equivalent ran: the CI script tests pass except `vite-prebundle.test.ts` (its 2 host-only tests), and `generated-code.sh check` exits 0.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
