# oversized-file: `packages/tddy-daemon/src/host_roster_wiring.rs`

**Location:** `packages/tddy-daemon/src/host_roster_wiring.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` step 3.5 file-length gate
**Metrics:** 630 production lines (563 at the merge-base) — measured `awk '/#[cfg(.*test/{exit}{n++}END{print n}'` over the whole PR range `origin/feature/host-roster/coder-schedule...HEAD`
**Restructure:** required — split the adapter constructions (`roster_lifecycles`, `build_roster_directory`, `build_roster_shells`, `build_roster_daemon_disk`, `resolve_coder_credential_source`) from the `wire_host_roster` composition and the `RosterHostIdsOverRoster` port adapter, `/code-restructuring` territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 597 (was 563) | #1127 (`#host-roster` 8/10) grew it by 34: the `HostActivityPublisher` wiring, the `session_notification_bus` field and `os_users_of` |
| 2026-12-06 | 597 → 599 | #1128 (`#host-roster` 9/10): grew by 2 at `origin/master` as the base — `WiredHostRoster` now also carries the wired lifecycles, which the host tools resolve a host's start, stop and scheduled shutdown through. The split stays deferred (operator instruction, both runs) |
| 2026-12-13 | 624 → 629 | #1236 (`#host-launch` 2/5): grew by 5 — `build_roster_shells` now answers the shared `ShellForHost` port (disk probe, install and probe resolve through it) and `wire_host_roster` threads it into `HostRosterDeps`. No other stack node touches this file (checked n3/n4/n5), but the split stays deferred: the growth is the feature's own one-port threading, and the standing operator-instruction deferral from #1127/#1128 is unchanged |
| 2026-12-20 | 629 → 630 | #1270 (host-level launch script store, operator decision B): `wire_host_roster` constructs `HostRosterDeps.launch_scripts`. Not split: the operator deferred all six on 2026-12-20 — [2026-12-20-oversized-files-grown-by-host-launch-store.md](../../../../docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md) |
| 2026-12-26 | 632 | **worse** by 2 (630 → 632): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 637 | **worse** by 5 (632 → 637): `#flat-deps` 14/15 (#1384) builds the `Fs` port for the roster's sources, owners and deps here. Split deferred: within the 5-line bound this streak restores |

## What the tool found

The file was already over the 500-production-line budget at the merge-base and #1127 grew it
further while wiring the publisher in.

## Why it matters here

This is the daemon's composition root for the roster: every new port the roster grows lands here as
another construction helper, and the file grows on every roster feature (n4, n7, n8 all touched it).

## What would close it

A `/code-restructuring` split moving the adapter builders into a sibling module, leaving
`wire_host_roster` and the wiring struct as the composition root. Deferred **by operator
instruction** in #1127's wrap ("no code restructuring or large-file split — write a deferral record
instead"); the next roster node that touches this file should take the split first.

## Verified by hand

2026-12-06 — counted at HEAD (`a39a04572`) and at the merge-base (`53e377307`); the growth is
exactly the publisher wiring described above.
