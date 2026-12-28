# Changeset: refactor(daemon-kernel): give the daemon config a library and the kernel an api of its values

**Date**: 2026-12-28
**Status**: ✅ Complete
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1472` · **Branch**: `feature/flat-ports/kernel-config` · **Title**: `refactor(daemon-kernel): give the daemon config a library and the kernel an api of its values (#flat-ports 2/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-kernel-config-initial-discovery.md).

## Affected Packages

- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-auth` — deep_module
- `packages/tddy-demo-vm-service` — deep_module
- `packages/tddy-model-registry` — deep_module
- `packages/tddy-screen-sharing` — deep_module
- `packages/tddy-telegram` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-kernel-config.txt` — this node's acceptance list

## Summary

Moves the daemon configuration into a library part and the kernel's values and existing traits into a new `:api`, and moves the six callers that need only those onto them. Cuts 6 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-daemon-kernel/config` — **new library part** `tddy-daemon-kernel-config`: `DaemonConfig` and the config value types, with loading taking its directories and environment as arguments (no `current_exe`, no global env reads inside)
- `packages/tddy-daemon-kernel/api` — **new `:api`**: `SessionCaller`, `CallerPrincipal`, the resolver aliases, `HOST_DOCUMENT_FRAME_BYTES`, `trim_to_option`, `agent_notification_limits`, `notification_markdown`, `RpcActivity`, and the `HeldSessions` / `OperatorChannel` / `UserScopedService` traits
- `LogConfig` moves from `tddy-log` (deep) to a library the config can name
- Deleting the rows P210, P366, P236, P166, P102, P349 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P210` | `tddy-model-registry` (deep_module) | `tddy-daemon-kernel` | 2,475 / 3,456 |
| `P366` | `tddy-tool-engine` (deep_module) | `tddy-daemon-kernel` | 11,842 / 10,696 |
| `P236` | `tddy-screen-sharing` (deep_module) | `tddy-daemon-kernel` | 2,895 / 2,408 |
| `P166` | `tddy-demo-vm-service` (deep_module) | `tddy-daemon-kernel` | 269 / 0 |
| `P102` | `tddy-daemon-auth` (deep_module) | `tddy-daemon-kernel` | 1,526 / 5,045 |
| `P349` | `tddy-telegram` (deep_module) | `tddy-daemon-kernel` | 972 / 575 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p2 of 16
**Unit:** stack `kernel` — position 1 of 3 (**p2** · p10 · p16)
**Base:** `master`
**Snapshot mode:** full
**Why stacked:** its values are what the nodes above it consume

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

None: this node depends on no other node.

## Draft PR contract

Commit 2: the rows P210, P366, P236, P166, P102, P349 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-kernel-config.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** p10, p16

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
- [x] Guide § Metrics / § Allowlist numbers updated — n/a, nothing to update: the guide copies no counts by its own rule (§ Allowlist: "this guide does not copy counts"; `allowlist.json` and `MAY_STAY` are the record), and the operator's 2026-12-28 no-row-counts rule forbids carrying totals into docs or PR bodies — decided and recorded in the PR's `## Decisions`

## Technical Changes

### State A (Current)

`tddy-model-registry`, `tddy-tool-engine`, `tddy-screen-sharing`, `tddy-demo-vm-service`, `tddy-daemon-auth` and `tddy-telegram` depend on the kernel for its config and value types. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-daemon-kernel-config` library; `sandbox_cgroup_config`, `agent_warmup_options` and `toolchain()` become kernel free functions so the config names no deep type.
- `tddy-daemon-kernel/api` with the values and traits; the kernel re-exports both.
- The six callers switch deps and paths; config-only tests load through the library.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-kernel-config.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Held start: `[G]` waits for flat-api n1 (#1456) on master**: the kernel `:api` names generated types from `tddy-service-interface`; this stack is based on master rather than joined to n1's, and its `[G]` starts once n1 lands (placement rule 1: a cross-unit dependency is resolved by holding the node).
- **Config loading is a library** only because it takes its paths and environment as arguments; if a read of the process environment must remain, that part stays in the kernel.
- **Kept here for tranche 4**: P182, P354 (`SessionNotification` names accounts, ssh-key and changeset values).

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [x] Validate changes
- [x] Wrap docs

## Validation Results

### Change Validation (@validate-changes)

**Last Run**: 2026-12-28
**Status**: ✅ Passed

**Summary**:
- Files changed: 118 (merge-base `f83d49c2e` → HEAD `0ac705864`)
- Stack gate: ✅ clean — `origin/master..HEAD` is this PR's own commits only (all `#flat-ports 2/16`); no rebase run here (the orchestrator owns the landing rebase)
- Stack boundary: ✅ clean — every § Responsibility item in code, `## Dependencies` is empty, no § Boundaries item crept in, no unplanned deletion
- Snapshot mode: full (off) — matches the header
- Risk assessment: Low (mechanical re-pointing; no behaviour change)

**Build validation** (scoped, Bazel with `--disk_cache=`, `TDDY_BAZEL` set):
- `//packages/tddy-daemon-kernel:all` ✅ · `//packages/tddy-log:all` ✅ (the two packages owning new parts)
- Library targets only, per the callers-are-library-only rule: `tddy-daemon-auth`, `tddy-demo-vm-service`, `tddy-model-registry`, `tddy-screen-sharing`, `tddy-telegram`, `tddy-telegram-control`, `tddy-tool-engine`, `tddy-agent-launch`, `tddy-daemon`, `tddy-session-lifecycle`, `tddy-session-split` — all ✅; the callers' tests run on CI
- Tests: `//packages/tddy-daemon-kernel/...` 22/22 ✅ · `//packages/tddy-log/...` 4/4 ✅ · `guard_test` + `lines_test` ✅ · `test-livekit_is_a_satellite` + `test-dependency_boundary_unit` (the workspace-cargo-files canaries) ✅
- `rustfmt --edition 2021 --check` over all 85 changed `.rs` files: ✅ clean
- Not run locally (per the operator's local/CI split): lint (CI's Rust lint check), the full acceptance list, and any caller's `:all` — CI covers them; the orchestrator posts the `#forcebuild`

**Checks**:
- No `tddy-daemon-kernel` implementation dep or `use tddy_daemon_kernel::` left in the six cut callers
- No `TODO(`/`unimplemented!(`/`todo!(` in the new parts
- No CI-script/manifest reference to any moved path (grepped `scripts/`, `.github/`, `bazel/`, every `*.manifest`)
- `bash scripts/run-ci-script-checks.sh` exit 0: script tests 68 passed / 0 failed / 1 not run (`vite-prebundle.test.ts`, host-only); generated code up to date

**Issues found and resolved here**:
- 🆕 `tddy-telegram-control/tests/telegram_mode_gate_acceptance.rs` (moved from `tddy-telegram`'s unit tests, plus the `rstest` dev-dependency naming its cases) — found during validation, verified as the changeset's moved-tests plan

### Test Validation (@validate-tests)

**Last Run**: 2026-12-28
**Status**: ✅ Passed

**Summary**:
- Tests analyzed: the moved and re-pointed suites of the six callers, the kernel's 22 test targets, the two new part unit targets
- Anti-patterns found: 0
- The moved mode-gate acceptance test keeps its assertion (line presence ⇔ `awaits_operator`) and gains a `Given/When/Then` body in its new package; every other test change is a `use`-path, target or fake switch only — assertions untouched (the § Boundaries contract)
- The `unwrap`/`expect` additions the diff shows are config-loading unit tests, not production paths

### Production Readiness (@prod-ready)

**Last Run**: 2026-12-28
**Status**: ✅ Ready

**Summary**:
- Mock code in production: 0
- Fallbacks added: 0
- Unimplemented features: 0 — the config library reads no process environment and names no deep type; the environment reads and config-to-crate mappings deliberately stayed in the kernel (documented in both READMEs and `daemon-kernel.md`)
- TODO/FIXME markers added by this PR: none

### Code Quality (@analyze-clean-code)

**Last Run**: 2026-12-28
**Overall Score**: 8/10 ⭐

**Summary**:
- Critical issues: 0
- Major issues: 0
- Minor issues: 4 oversized-file records re-measured (below)

**File-length gate (≥ 500 production lines)**: no file was pushed past 500 by this PR; 5 files at or over were re-measured — `log_backend.rs` 867 → 659 (**better**: seam A done by this PR's config move), `auth.rs` 579 → 579, `acp_service.rs` 662 → 662, `screen_sharing_service_tests.rs` 1401 → 1401 (all touched and unchanged; rows added to their records), `guard_test.py` 1073 → 1067. No decomposition owed; no file shared with #1481 was split.

**Recommendations**:
- The remaining `log_backend` seams (policy matching, rotation) are recorded, narrowed, in `packages/tddy-log/docs/code-issues/oversized-file-log-backend.md`
