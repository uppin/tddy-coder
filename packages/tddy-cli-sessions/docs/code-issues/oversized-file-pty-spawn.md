# oversized-file: pty_spawn

**Location:** `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 540 → 615 production lines (+75 by `#supervised-rpi5` 5/5, PR #1253:
supervised cross-user PTY routing through `SupervisorPtyBroker` +
`PtyRuntime::adopt_with_exit_hook`)
**Restructure:** required — a split of the spawn paths from the main-lifecycle helpers,
a `/code-restructuring` job of its own
**Status:** Open — regressed 2026-12-19 (540 → 615, still over); split deferred by the
operator, 2026-12-19 (PR #1253 wrap); unclaimed

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 530 → 540 | first detection, at the gate; #1189 grew it by 10 lines |
| 2026-12-19 | 540 → 615 | #1253: supervised cross-user PTY routing (`SpawnBackendChoice`, `SupervisorPtyBroker` + `adopt_with_exit_hook` path). Touched, not closed; the split stays deferred by operator decision (2026-12-19, PR #1253 wrap) |
| 2026-12-26 | 592 | **worse** by 1 (591 → 592): `#flat-deps` 12/15 (#1382), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 592 | unchanged (592 → 592): `#flat-deps` 14/15 (#1384) passed the `Fs` port through calls here and did not grow the file |
| 2026-12-30 | 603 | smaller by 3 (606 → 603): `#flat-t4` 62 (#1613), the supervised spawn goes through the `UserTerminals` port. Still over; split stays deferred |
| 2027-01-02 | 603 | unchanged (603 -> 603): `#flat-t4` 46b (#1687), the spawns go through the `PtySpawner` port |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`). The file was
already at 530 lines before this PR.

## What would close it

A deliberate split of the spawn paths from the main-lifecycle helpers. Deferred here by
the standing instruction for this work item: no restructuring or file splits — record
deferrals instead (see `oversized-file-sessions-drawer-screen.md` in
`tddy-session-web`). Defer to a follow-up branch after the `#hard-stop` stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above). Not re-derived by an
analyzer.
