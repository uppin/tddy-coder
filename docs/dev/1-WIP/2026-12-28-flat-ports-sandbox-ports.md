# Changeset: refactor(sandbox): put materialising, logging and context directories behind ports

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1483` · **Branch**: `feature/flat-ports/sandbox-ports` · **Title**: `refactor(sandbox): put materialising, logging and context directories behind ports (#flat-ports 11/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-sandbox-ports-initial-discovery.md).

## Affected Packages

- `packages/tddy-sandbox` — deep_module
- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-sandbox-cgroups` — deep_module
- `packages/tddy-sandbox-darwin` — deep_module
- `packages/tddy-sandbox-recipes` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-session-files` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-sandbox-ports.txt` — this node's acceptance list

## Summary

Puts the sandbox's host effects behind ports and moves seven callers onto them. Cuts 7 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Sandbox `:api` gains `SandboxLog`, `PlanMaterializer { copies, symlinks, secrets }`, `ExecReadProbe`, `ContextDirBuilder`, `ContextTree { manifest, reach, link, prepare_write, mark_stale, clear_stale }`
- Deleting the rows P507, P497, P499, P504, P422, P466, P525 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P507` | `tddy-sandbox-runner` (deep_module) | `tddy-sandbox` | 2,822 / 1,953 |
| `P497` | `tddy-sandbox-cgroups` (deep_module) | `tddy-sandbox` | 735 / 621 |
| `P499` | `tddy-sandbox-darwin` (deep_module) | `tddy-sandbox` | 408 / 1,190 |
| `P504` | `tddy-sandbox-recipes` (deep_module) | `tddy-sandbox` | 607 / 928 |
| `P422` | `tddy-agent-launch` (deep_module) | `tddy-sandbox` | 35,830 / 20,897 |
| `P466` | `tddy-daemon-sandbox` (deep_module) | `tddy-sandbox` | 4,789 / 4,303 |
| `P525` | `tddy-session-files` (deep_module) | `tddy-sandbox` | 4,490 / 2,655 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p11 of 16
**Unit:** stack `sandbox` — position 2 of 2 (p3 · **p11**)
**Base:** `feature/flat-ports/sandbox-values`
**Snapshot mode:** full
**Why stacked:** it compiles against what p3 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `p3` sandbox-values (`feature/flat-ports/sandbox-values`) | its `:api` additions — rows T62, P455, P501, P535, P530, P542 cut | this PR's code names them | change p3's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P507, P497, P499, P504, P422, P466, P525 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-sandbox-ports.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once p3 is green
**Blocks:** nothing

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

- [x] The ports of § Responsibility that landed: the `:api`'s `PlanMaterializer`, `ExecReadProbe`, `ContextDirBuilder`, `ContextTree` and the `SandboxPorts` handle, implemented by `tddy-sandbox`'s `SandboxEffects`; `SandboxLog` is superseded (see `## Decisions & Trade-offs`)
- [x] Each caller of the rows P497, P499, P504, P507 moved (production and tests), BUILD and Cargo deps switched
- [ ] Each caller of the rows P422, P466, P525 moved — stopped at the `DaemonSessionHost` wall (see `## Decisions & Trade-offs`); their rows are restored while their edges stand
- [x] Ports injected by wiring (`tddy-daemon`, `tddy-sandbox-app` to follow in the node that finishes the cut); moved tests green in their new package (`tddy-sandbox-darwin/whole/wiring-tests`)
- [x] Rows P497, P499, P504, P507 deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Rows P422, P466, P525 deleted; guard green with those cuts
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Seven crates call the sandbox's materialise, log, context-directory and exec-read functions directly. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- Ports implemented in `tddy-sandbox`, injected by `tddy-daemon` and `tddy-sandbox-app`.
- `tddy-daemon-sandbox` tests that materialise for real move to a wiring test package.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-sandbox-ports.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **`SandboxLog` is superseded by an ownership move** (decided by this stage, 2026-12-28). The egress-log diagnostics (`append_line_on`, `format_egress_logs_on`, `format_sandbox_diagnostics_on`) and the runner env (`process_jail_env`, `scratch_runner_env`, `session_id_from_env`) moved into `tddy-sandbox-runner`, whose protocol they are — the `TDDY_SANDBOX_*` env keys and the log names are what the runner reads and writes. Every user already depended on the runner (rows P14, P22, P23, P161, P225, P227, P300, P377), so no edge is added, no log port is threaded through the daemon-sandbox and agent-launch call graphs, and the tests that read real egress logs keep the real formatting. The `:api` gained the four remaining ports (`PlanMaterializer`, `ExecReadProbe`, `ContextDirBuilder`, `ContextTree`) plus the `SandboxPorts` handle the wiring injects, implemented by `tddy-sandbox`'s `SandboxEffects`.
- **Partial cut — rows P422, P466, P525 stand** (decided by this stage, 2026-12-28). Cutting them moves their callers' spawn and context-sync paths behind the ports, and every injection route for those paths runs through `tddy-session-lifecycle`'s `DaemonSessionHost`: `LaunchSessions`, `SplitSessions` and `LocalExecTools` are all built from host fields in `handler_state`, and the host is constructed by `DaemonSessionHost::new`, whose 149 call sites (production wiring plus test hosts across six packages) would all need the ports — or the host grows a `HostPorts`-style unwired default and a `with_sandbox_ports` installer, which forces every suite that drives a real jail or a real context sync through the host (`agent-launch`'s `host_launch_*`, the `sandboxed_*` suites of `tddy-session-lifecycle` and `tddy-daemon-rpc`, the context suites of `tddy-session-files`) to move to wiring-tests packages, far beyond the one move this changeset planned (`tddy-daemon-sandbox`'s materialising tests). Neither route could be verified in this stage (no cargo; Bazel scoped to the touched packages; the callers' tests run on CI), so the stage cut the four rows whose injection routes it could finish and verify — P507, P497, P499, P504 — and restored the three rows whose edges stand. Options for the finisher: (a) thread the ports through `DaemonSessionHost::new` and update the call sites, with CI as the verifier; (b) the `HostPorts`-unwired installer plus the wiring-test moves; (c) split the finish into its own node on the changeset's stack.


## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [ ] TDD Green — cut every edge (P507, P497, P499, P504 cut; P422, P466, P525 stand — see `## Decisions & Trade-offs`)
- [ ] Validate changes
- [ ] Wrap docs
