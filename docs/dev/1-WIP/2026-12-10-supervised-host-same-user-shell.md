# Changeset: Run same-user OS-user shell commands without the supervisor

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 2 — one crate, unit/integration tests, no contract change

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-same-user-shell-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Route `OsUserShell` commands whose `os_user` is this process's own user through the forked path regardless of backend, using `plan_privilege_change`'s `PrivilegeChange::None` verdict — the same same-user test `spawner.rs` already applies.

## Boundaries

No change to the relayed path, the supervisor wire, or `SpawnBackendChoice::from_environment`; no fallback — a different user under a supervisor still relays and still fails hard when the supervisor refuses.

## Placement

**Streak:** `#supervised-host` — n2 of 7
**Unit:** stack `exec-roots-sh` — position 2 of 3 (n1 · **n2** · n7)
**Base:** `feature/supervised-host/exec-roots-sh` (n1)
**Why stacked:** n7's brokered runner reuses this same-user routing for daemon-user probes; streak order places it above n1.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` exec-roots-sh | the resolved `/bin/sh` under `exec_roots` in rendered policy | nothing at compile/test time (its fake policies name roots explicitly) | render or migrate install policy |

## Draft PR contract

First push of this PR: the same-user routing decision (a testable `plan_privilege_change_from`-style seam) plus the failing tests below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test runs as the current user against a nonexistent supervisor socket; no predecessor behaviour is exercised
**Concurrent with:** n1, n3, n4, n5, n6
**Blocks:** n7 (its daemon-user probes exercise this routing)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7      n2 ⇒ n7      (n3, n4, n5, n6: standalone)

## Affected Packages

- **tddy-spawn**: [src/os_user_shell.rs](../../packages/tddy-spawn/src/os_user_shell.rs), [tests/os_user_shell.rs](../../packages/tddy-spawn/tests/os_user_shell.rs)

## Scope

- [ ] Same-user + supervisor backend executes locally with stderr intact
- [ ] Other-user relay and forked paths unchanged
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`RemoteShell for OsUserShell` matches only on `backend` (`os_user_shell.rs:407-420`): `Supervisor{..}` always relays. The error surfaces as `the remote shell could not be started: tddy-supervisor at /run/tddy-supervisor.sock: Permission denied (os error 13)`.

### State B (Target)

Dispatch first asks `plan_privilege_change` for the target account: `None` (same user) → forked path; `Drop` → the backend's path (relay under a supervisor, forked worker otherwise); refusal → the existing readable error.

### Delta

- `packages/tddy-spawn/src/os_user_shell.rs`: same-user decision in `exec`/`exec_streamed` dispatch (file already 554 lines — keep the edit minimal, no split; see repo rule on oversized files).
- `packages/tddy-spawn/tests/os_user_shell.rs`: acceptance tests.

## Acceptance Tests

### tddy-spawn (`packages/tddy-spawn/tests/os_user_shell.rs`)

- [ ] `a_same_user_shell_under_a_supervisor_backend_runs_without_the_supervisor` — `SpawnBackendChoice::Supervisor` naming a socket that does not exist, `os_user` = current user: `id -un` succeeds and stderr is carried (the forked path's contract).
- [ ] `an_other_user_shell_under_a_supervisor_backend_still_relays` — a user that is not this process's: the call fails naming the supervisor socket, proving no silent local downgrade.

## Decisions & Trade-offs

- **Planner's choice (operator away):** reuse `plan_privilege_change` rather than comparing user names — uid/gid equality is the existing, tested verdict. Self-approved acceptance-test review recorded here.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-same-user-shell-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p tddy-spawn`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-spawn -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
