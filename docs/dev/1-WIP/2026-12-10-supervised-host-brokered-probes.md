# Changeset: Broker as-user probes through the supervisor on supervised hosts

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — several crates, async port, supervisor relay semantics

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-brokered-probes-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

- ✅ RESOLVED HERE — [2026-09-06-unprivileged-daemon-cannot-probe-another-os-user.md](../todo/2026-09-06-unprivileged-daemon-cannot-probe-another-os-user.md): "the supervisor brokers the spawn" is implemented here for every `spawn_as_user` probe call site; wrap deletes the entry.
- ⚠ DURING — [2026-11-08-install-renders-configured-harness-exec-roots.md](../todo/2026-11-08-install-renders-configured-harness-exec-roots.md): brokered probe programs (`tmux`, `gh`, `cat`, `find`) must sit under `exec_roots` on a real host; that remains an operator entry, recorded not fixed here.

## Responsibility

Introduce one brokered as-user runner port (program + args as an OS user → stdout/exit, stderr degraded exactly as the existing relayed shell's) implemented over the supervisor's relayed spawn in `tddy-spawn`, wire it from the daemon's `SpawnBackendChoice` into `tddy-host-service`'s builders and roster wiring and `tddy-cli-sessions`' tmux runs, and route every production `spawn_as_user` probe call site through it.

## Boundaries

Session spawning (`spawner::spawn_as_user`, already brokered) untouched; `interactive()`'s `sudo` PTY stand-in untouched (`docs/dev/todo/2026-12-09-os-user-shell-wiring-seams.md` stays open); no fallback — backend choice is explicit from `SpawnBackendChoice`, never try-local-then-relay.

## Placement

**Streak:** `#supervised-host` — n7 of 7
**Unit:** stack `exec-roots-sh` — position 3 of 3 (n1 · n2 · **n7**)
**Base:** `feature/supervised-host/same-user-shell` (n2)
**Why stacked:** consumes n1's `/bin/sh` exec root on a real host and n2's same-user routing; both are ancestors here.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` exec-roots-sh | resolved `/bin/sh` under `exec_roots` | relayed probe commands are permitted on a real host | render/migrate install policy |
| `n2` same-user-shell | `OsUserShell` same-user local routing via `plan_privilege_change` | daemon-user probes run locally through the same verdict | change `OsUserShell`'s dispatch |

## Draft PR contract

First push of this PR: the runner port trait + `tddy-spawn` surface with `TODO(n7)` bodies, plus the failing tests below. `/green` completes it in this same PR; it never merges in this state.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no — its daemon-user probe tests exercise n2's same-user routing behaviour, and its relayed tests assume n1's rendered root in the fake policy
**Concurrent with:** nothing in wave 1 blocks it at compile time; start after n2 greens
**Blocks:** nothing

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7      n2 ⇒ n7      (n3, n4, n5, n6: standalone)

## Affected Packages

- **tddy-spawn**: brokered runner over the relayed spawn
- **tddy-host-service**: `service/builders.rs`, `host_tooling/subprocess.rs`, `host_private_key.rs`, `github_cli.rs`
- **tddy-daemon**: `host_roster_wiring.rs`, daemon wiring of the runner
- **tddy-cli-sessions**: `tmux.rs` (949 lines — minimal edit, no split)
- **tddy-daemon-rpc**: `catalog/ports.rs` probe routing

## Scope

- [ ] Runner port + supervisor implementation; same-user via n2's verdict
- [ ] All named call sites routed; direct path retained for unsupervised hosts
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`spawn_as_user::{run_capture_as_user,run_output_as_user,start_output_as_user}` fork + `pre_exec` setuid; a non-root daemon gets `CannotBecomeUser` for any other user before forking. Call sites listed in the PRD/discovery. The brokered capture precedent is `OsUserShell::exec_relayed` (stdout + exit over the relay socket; stderr logged by the supervisor).

### State B (Target)

Call sites hold an injected runner: `Supervisor{..}` → relayed spawn of the exact program+args as the OS user; `ForkedWorker` → today's `spawn_as_user`; same-user → local (n2). Wiring threads the daemon's adopted `SpawnBackendChoice` through `builders.rs`/`host_roster_wiring.rs`/tmux construction.

## Acceptance Tests

### tddy-spawn (brokered runner)

- [ ] `a_brokered_run_returns_the_programs_stdout_and_exit` — against the fake supervisor harness: program output and exit code return; a program outside the fake policy's `exec_roots` is refused naming the supervisor.

### tddy-host-service / tddy-cli-sessions

- [ ] `a_tooling_probe_runs_through_the_brokered_runner` — probe with an in-memory runner double returns its classification without any direct spawn.
- [ ] `tmux_sessions_are_listed_through_the_brokered_runner` — `list_tmux_sessions` over the double parses the listing; direct-path tests stay green.

## Decisions & Trade-offs

- **Planner's choice (operator away):** one runner port reused by all call sites over per-site brokering; relayed stderr degradation accepted as the existing relay's known limit. Self-approved acceptance-test review recorded here.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-brokered-probes-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p <pkg>` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
