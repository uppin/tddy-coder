# Changeset: refactor(daemon-kernel): put OS users, paths and privilege behind ports

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1481` · **Branch**: `feature/flat-ports/kernel-users` · **Title**: `refactor(daemon-kernel): put OS users, paths and privilege behind ports (#flat-ports 10/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-kernel-users-initial-discovery.md).

## Affected Packages

- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-app-debug` — deep_module
- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-spawn` — deep_module
- `packages/tddy-terminal-rpc` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-kernel-users.txt` — this node's acceptance list

## Summary

Puts the kernel's OS-user lookups and run-as-user behind ports, moves the privilege planners into a library, and moves five callers onto them. Cuts 5 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Kernel `:api` gains `UserDirs { sessions_base_for_user, projects_path_for_user, repos_base_for_user }` (the per-user tddy-data-root path layout, the kernel's `OsUserDirs` its real resolver) and the `NoHeldSessions` null holder beside the `HeldSessions` port
- `packages/tddy-daemon-kernel/privilege` — **new library part**: the account resolvers, the privilege types and drop planners, and the environment and `PATH` a child impersonating a user runs with (the per-user settings read, the program lookup, the tool-path anchoring)
- The run-as-user machinery (`spawn_as_user`'s run entry points, `pre_exec_stages`, `toolchain` with the config-to-toolchain mapping) returns to `tddy-spawn`, its owner — see `## Decisions & Trade-offs`
- Deleting the rows P40, P60, P343, P361, P403 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P40` | `tddy-app-debug` (deep_module) | `tddy-daemon-kernel` | 2,334 / 1,524 |
| `P60` | `tddy-cli-sessions` (deep_module) | `tddy-daemon-kernel` | 4,909 / 3,345 |
| `P343` | `tddy-spawn` (deep_module) | `tddy-daemon-kernel` | 4,191 / 2,720 |
| `P361` | `tddy-terminal-rpc` (deep_module) | `tddy-daemon-kernel` | 2,555 / 3,344 |
| `P403` | `tddy-worktree-service` (deep_module) | `tddy-daemon-kernel` | 6,081 / 7,994 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p10 of 16
**Unit:** stack `kernel` — position 2 of 3 (p2 · **p10** · p16)
**Base:** `feature/flat-ports/kernel-config`
**Snapshot mode:** full
**Why stacked:** it compiles against what p2 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `p2` kernel-config (`feature/flat-ports/kernel-config`) | its `:api` additions — rows P210, P366, P236, P166, P102, P349 cut | this PR's code names them | change p2's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P40, P60, P343, P361, P403 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-kernel-users.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once p2 is green
**Blocks:** p16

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
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

`tddy-app-debug`, `tddy-cli-sessions`, `tddy-spawn`, `tddy-terminal-rpc` and `tddy-worktree-service` reach into the kernel for user directories, privilege dropping and run-as-user. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- Ports in the kernel `:api`, implemented by the kernel and injected by `tddy-daemon` (and `tddy-coder-cli` / `tddy-tools-cli` where those build the callers).
- `privilege` library part.
- The callers switch; tests use small fakes in the caller's own test code.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-kernel-users.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Fakes live in each caller's tests**, which is allowed (a test may implement an `:api` trait).
- **`ProcessAsUser` was not built** (green-stage decision, recorded): its only planned consumer was `tddy-cli-sessions`' `run_output_as_user`, and the run machinery returned to `tddy-spawn`, whose deep edge `P65` the crate already holds — so the one-line import covers it. A port with no consumer would be dead surface; p16 may yet add one if a consumer appears. Alternatives: inject the port through `tddy-cli-sessions`' tmux free functions (every `run_tmux_as_user` call site, four files, no behaviour gained), or keep the machinery in the kernel (impossible: `tddy-spawn` could then neither re-export it for `tddy-daemon-rpc` nor use `pre_exec_stages` without a new forbidden edge in one direction or the other).
- **`UserDirs` carries the three tddy-data-root resolvers** (not the four the discovery listed): `home_dir_for_user` is a passwd lookup and lives in the `privilege` library beside the other account lookups (`resolve_pty_os_user`, `resolve_target_account`), where `tddy-spawn`'s tests reach it without a fake. The port is implemented by the kernel's `OsUserDirs` and injected by the daemon wiring; `tddy-app-debug` and `tddy-worktree-service` hold it.
- **The `privilege` library holds the whole "becoming another OS user" surface**, not only the drop planners: the passwd/group resolvers (stateless libc value reads, like the config library's Fs-port reads are parameter-injected), the planners, and from `spawn_as_user` its pure half (`merge_spawn_child_path`, `find_program_on_spawn_child_path`, `resolve_tool_path`, the token variables) and from `user_paths` the per-user `~/.tddy/config.yaml` read. The kernel re-exports every name, so the callers whose kernel rows stay this tranche changed nothing.
- **The run machinery returned to `tddy-spawn`** (`spawn_as_user`'s run entry points, `pre_exec_stages`, `toolchain` with the config-to-toolchain mapping): the spawn subsystem is its owner, `tddy_spawn::spawner::…` keeps resolving for `tddy-daemon-rpc` and the rest, and host-service/session-lifecycle/session-split re-pointed `use` paths only (their rows to `tddy-spawn` — P193, P308, P334 — already exist).
- **The LiveKit identity builders take the daemon's routing id as a parameter** (`livekit_spawn_daemon_instance_id`, `livekit_creds_from_config`): `daemon_identity` stays kernel-side for p16 to deliver as a value, and the four callers (agent-launch, session-lifecycle, telegram-control, the daemon wiring) hand the id in — the same function, resolved by the caller that owns the config.
- **`NoHeldSessions` moved into the kernel api**: the port's null holder belongs beside the port, and `tddy-worktree-service` (whose kernel edge this PR cuts) constructs it as its default.
- **Two Given-phase smoke lines dropped** from `worktrees_rpc` and `worktree_files_rpc`: they smoke-tested the kernel's passwd resolution for the current user, whose subject left this crate's graph with the port; the tests' own NOT_FOUND assertions are unchanged.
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
