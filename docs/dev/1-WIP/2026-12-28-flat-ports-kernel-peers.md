# Changeset: refactor(daemon-kernel): put peer calls behind a port and pass the daemon identity as a value

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1488` · **Branch**: `feature/flat-ports/kernel-peers` · **Title**: `refactor(daemon-kernel): put peer calls behind a port and pass the daemon identity as a value (#flat-ports 16/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-kernel-peers-initial-discovery.md).

## Affected Packages

- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-livekit` — deep_module
- `packages/tddy-host-service` — deep_module
- `packages/tddy-session-files` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-kernel-peers.txt` — this node's acceptance list

## Summary

Puts the kernel's peer forwarding behind a port and moves `tddy-daemon-livekit`, `tddy-host-service` and `tddy-session-files` onto it. Cuts 3 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Kernel `:api` gains `PeerCalls { is_connected, forward_timeout, forward_* }` (boxed forms of the generic forwards) and the `DaemonIdentity { instance_id, base_instance_id }` value
- The peer-forwarding surface moves into the kernel `:api` beside them: `CommonRoom`, the typed peer calls (`peer_calls`), the stream relay, the routing vocabulary (`PeerRoute`, `classify_peer_route`, `daemon_rpc_identity`, `session_room_name`, the two `PEER_FORWARD_*` deadlines) and the saturating `now_unix_ms` — see `## Decisions & Trade-offs` for what moved and why
- Deleting the rows P114, P190, P273 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P114` | `tddy-daemon-livekit` (deep_module) | `tddy-daemon-kernel` | 5,577 / 4,941 |
| `P190` | `tddy-host-service` (deep_module) | `tddy-daemon-kernel` | 11,591 / 8,350 |
| `P273` | `tddy-session-files` (deep_module) | `tddy-daemon-kernel` | 4,490 / 2,655 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p16 of 16
**Unit:** stack `kernel` — position 3 of 3 (p2 · p10 · **p16**)
**Base:** `feature/flat-ports/kernel-users`
**Snapshot mode:** full
**Why stacked:** it compiles against what p2, p10 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `p2` kernel-config (`feature/flat-ports/kernel-config`) | its `:api` additions — rows P210, P366, P236, P166, P102, P349 cut | this PR's code names them | change p2's api or re-add a row it cut |
| `p10` kernel-users (`feature/flat-ports/kernel-users`) | its `:api` additions — rows P40, P60, P343, P361, P403 cut | this PR's code names them | change p10's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P114, P190, P273 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-kernel-peers.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** once p2, p10 is green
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

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class (no new part was needed: the peer surface moved into the kernel's existing `:api` target, which needs no row)
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package (no test needed moving: every test stayed in its crate and follows its crate's new `use` paths; the `PeerCalls` port is implemented for the `CommonRoom` the wiring already injects)
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Three crates call `peer_calls::forward_*` and read the daemon identity from the kernel. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `PeerCalls` implemented by the kernel over `CommonRoom`, injected by `tddy-daemon`.
- The identity is computed once in `tddy-daemon` and passed as a value.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-kernel-peers.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **`CommonRoom` stays in the kernel**: only the forwarding is behind the port.
- **The whole peer-forwarding surface moved into the kernel `:api`, not only the port** (green-stage decision, recorded): `CommonRoom`, the typed peer calls, the stream relay, the routing vocabulary and `now_unix_ms`. `tddy-daemon-livekit` *constructs* rooms — it builds the `LiveKitPeerForwarder` over the `tddy-daemon-extensions` `PeerForwarder` contract and hands the room to `tddy-host-service`'s `PeerRouting`, which hands it to `tddy-session-files` — so a room type only the kernel could name would strand every one of them. The api's deps grew by the `tddy-daemon-extensions` contract, the `tddy-daemon-kernel-config` library, `tddy-service-interface` and `prost`/`tokio`/`libc`/`log` — every one a contract, library, interface or third-party crate, as an interface may. Alternatives considered: a `contract` part holding the room (its relaying and deadline logic is behaviour beyond "methods of its own types", and it cannot hold `peer_calls`, which names the proto types), or keeping the room kernel-side (impossible: the row P114 would stand).
- **`PeerCalls` is implemented for `CommonRoom` in the `:api`, not by the kernel crate with a wiring injection** (green-stage decision, recorded): `tddy-session-files` receives its room from `tddy-host-service`'s `PeerRouting` — a deep module, not the wiring — so an implementation only `tddy-daemon` could build would strand it. The room's injection is unchanged (`tddy-daemon` builds it through livekit's `peer_routing_over`); the port is what a caller that may name only the api holds, and the typed host-document reads go through it.
- **`DaemonIdentity` and its `for_config` landed in the `:api`; the `local_*` derivations moved with it** (green-stage decision, recorded): callers that derive from a held config keep deriving — `tddy-host-service` derives at ten sites over the config it already holds, and passing the value in would re-plumb every constructor with no behaviour change. The value is there for callers that hold both ids; the full value-injection is tranche 4's, with the other identity rows (P131, P321).
- **The `*_via_livekit` re-exports of the typed peer calls are deleted**: no importer remained outside the crate — the session forwarding callers they were held for have moved.
- **`tddy-session-files`' sessions base is the configured data root**: both call sites passed the root as the config dir, for which `user_paths::sessions_base_for_user` is the identity; the per-user lookup on that path went, the token-to-OS-user check before it stays. No behaviour change.
- **Guide § Metrics / § Allowlist numbers not written here** (orchestrator rule: no row counts in docs); the numbers are the wrap stage's to record from `allowlist.json` and `MAY_STAY`, the source of truth.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
