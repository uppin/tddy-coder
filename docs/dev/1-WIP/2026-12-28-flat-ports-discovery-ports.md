# Changeset: refactor(discovery): put the chat client, profiles, warm-up and agent definitions behind ports

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1486` · **Branch**: `feature/flat-ports/discovery-ports` · **Title**: `refactor(discovery): put the chat client, profiles, warm-up and agent definitions behind ports (#flat-ports 14/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-discovery-ports-initial-discovery.md).

## Affected Packages

- `packages/tddy-discovery` — deep_module
- `packages/tddy-acp` — deep_module
- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-coder` — deep_module
- `packages/tddy-model-registry` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-discovery-ports.txt` — this node's acceptance list

## Summary

Puts the discovery crate's I/O behind ports and moves `tddy-acp`, `tddy-agent-launch`, `tddy-coder` and `tddy-model-registry` onto them. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Discovery `:api` gains `ChatCompletions { complete }` (and a factory by base URL), `HarnessProfileSource`, `AgentWarmup`, `AgentDefSource`; `tddy-coder` owns a `SpecializedBackendFactory`
- Deleting the rows P5, P15, P78, P211 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P5` | `tddy-acp` (deep_module) | `tddy-discovery` | 403 / 583 |
| `P15` | `tddy-agent-launch` (deep_module) | `tddy-discovery` | 35,830 / 20,897 |
| `P78` | `tddy-coder` (deep_module) | `tddy-discovery` | 6,626 / 9,235 |
| `P211` | `tddy-model-registry` (deep_module) | `tddy-discovery` | 2,475 / 3,456 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p14 of 16
**Unit:** stack `discovery` — position 2 of 2 (p6 · **p14**)
**Base:** `feature/flat-ports/discovery-vocabulary`
**Snapshot mode:** full
**Why stacked:** it compiles against what p6 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `p6` discovery-vocabulary (`feature/flat-ports/discovery-vocabulary`) | its `:api` additions — rows P107, P231, P250, P292, P323, P367, T38 cut | this PR's code names them | change p6's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P5, P15, P78, P211 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-discovery-ports.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once p6 is green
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

- [x] The targets of § Responsibility — the four ports joined the existing `:api` (no new part, so no new `crates.json` row and no new README)
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; the callers' tests green against the port seam
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist — nothing to update: the guide keeps no counts (§ Allowlist: "The rows themselves are the record"), and the no-row-counts rule forbids writing totals into it

## Technical Changes

### State A (Current)

Four crates call the OpenAI client, the profile and definition loaders and the warm-up directly. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- Ports implemented in `tddy-discovery`, injected by `tddy-daemon` and `tddy-coder-cli`.
- `tddy-agent-launch` (over 10,000 lines) gets only parameter and `use` changes.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-discovery-ports.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Kept for tranche 4**: P133 (the catalog service moves into `tddy-daemon-rpc`, which is over its size limit) and P89, P262, P374 (live subagent sessions and the roster).
- **The canonical directory readers live in the `:api`** (green stage): `AgentDefSource` and `HarnessProfileSource` ship their read as the port's provided implementation ([`DirectoryAgentDefs`], [`DirectoryHarnessProfiles`]) — pure over the filesystem port — because the model-registry name-guard tests pin the guard against real YAML files, so the real source has to be constructible without the implementation crate. The implementation's `load_agent_defs_on` / `load_harness_profiles_on` remain as the old delegating paths. Alternatives: moving those two guard tests to a wiring package (no such package for the registry, and the guard is the store's own behaviour) or duplicating the read in the tests.
- **The launch ports ride the host's `HostPorts`** (green stage): `harness_profiles` and `agent_warmup` join the session host's port set with the api's `NoHarnessProfiles` / `NoAgentWarmup` as the unwired defaults, wired by the composition root with `with_harness_profiles` / `with_agent_warmup` — the host's established port convention, and the only one that leaves the dozens of `DaemonSessionHost::new` test call sites untouched. Production always wires them.
- **Test adaptations at the port seam** (green stage; no assertion intent lost): the tddy-acp acceptance suite scripts the chat and records what the factory was built from — the bearer-header and hung-provider wire assertions moved to the OpenAI client's own tests in `tddy-discovery`, which own them; the tddy-coder backend tests use a recording factory handing out a def-echoing backend — the credential-header assertion moved to the backend's own tests; the model-chat acceptance stands an OpenAI-compatible POST at the port seam, keeping its end-to-end assertions against the same stub endpoints.
- **`run_main` gained a `SpecializedAgentPorts` parameter** (green stage): the def source and the backend factory a run reaches its specialized agents through, wired by both binaries (`tddy-coder-cli`, `tddy-demo`).
- **Callers' `Cargo.toml` keep the `tddy-discovery` path dep** (green stage): the `:api` has no Cargo.toml of its own, so the implementation crate stands in for `tddy_discovery_api` in the cargo graph; Bazel is the build of record and carries the real `:api` edge.
- **The unwired `No*` defaults refuse** (validate stage, per the orchestrator's port rule): `NoHarnessProfiles::load_profiles_on` now returns `Err(HarnessProfileSourceError::NotWired)` (the trait answers `Result<Vec<HarnessProfile>, HarnessProfileSourceError>`, the canonical directory read as its default impl) and `NoAgentWarmup::warm_up_agents` refuses a start that names seeded agents (an empty list is still `Ok(())`, the trait's own contract). An empty profile list read exactly like "this name is no profile" and a waved-through roster are made-up answers — the fallback the port rule forbids. `apply_harness_profile` maps the refusal to `Status::internal` naming the wiring. Every host that serves starts must therefore wire the ports: production already did (`mount_host.rs`); this stage wired the canonical reader into every test host construction (148 sites across `tddy-session-lifecycle`, `tddy-daemon`, `tddy-daemon-rpc`, `tddy-room-testkit`, `tddy-telegram-control` and their whole crates) and an answering `AgentWarmup` fixture into the five hosts whose suites seed agents (`test_util.rs`, `sandboxed_claude_support`, `sandboxed_cursor_cli_acceptance`, `tddy-daemon`'s `session_agent_remote_acceptance`). The gate's own behavior — probes, budgets, the never-ready error — stays `tddy-discovery`'s suite.
- **Oversized files this PR touched were not split** (validate stage): `tddy-coder/src/run.rs` (+16), `tddy-model-registry/src/store.rs` (+12), `tddy-model-registry/src/acp_service.rs` (+10), `tddy-daemon/src/runtime/mount_host.rs` (+6) were all already over the 500-production-line budget; this PR's growth is port-threading parameters, and a no-behaviour-change refactor node does not restructure its callers (the same bound `#1456` recorded). Each record in `packages/*/docs/code-issues/` carries the measured row; all stay open, unclaimed.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [x] Validate changes
- [ ] Wrap docs
