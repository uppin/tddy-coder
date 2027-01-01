# oversized-file: roster.rs

**Location:** `packages/tddy-host-roster/src/roster.rs`
**Category:** oversized-file
**Detected:** 2026-12-14 — `/pr-wrap` step 3.5 file-length gate over PR #1239 (`#host-launch` 5/5);
measured to the first `#[cfg(test)]`
**Metrics:** **530 production lines** (459 on the stack base `1ea12d57`) · budget 500 · 1.04× over
**Restructure:** not designed — the worktree-scope store and key normalisation beside the
host-scope roster they extend is the obvious seam
**Status:** Open — pushed past 500 by #1239 (+59); split deferred to a follow-up after the
`#host-launch` stack lands, per the operator ruling (no splits in this streak) —
**unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-14 | 459 → 518 | #1239: the worktree script scope on the roster model, its repository key and the put/get set. Not split: operator ruling defers all splits in this streak |
| 2026-12-19 | 518 → 519 | #1256: the install answers the set read back from the store after recording. One-line bug fix; split still deferred per the operator's brief — [2026-12-19-split-host-roster-roster-rs.md](../../../../docs/dev/todo/2026-12-19-split-host-roster-roster-rs.md) |
| 2026-12-20 | 519 → 530 | #1270 (host-level launch script store, operator decision B): put / get / install / worktree put and get read and write the host-level `LaunchScriptStore` under the caller's tddy home (`HostRosterDeps.launch_scripts`). Not split: the operator deferred all six on 2026-12-20 — [2026-12-20-oversized-files-grown-by-host-launch-store.md](../../../../docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md) |
| 2026-12-26 | 530 → 532 | **worse** by 2: `#flat-deps` 14/15 (#1384), `HostRosterDeps.fs` and the session-dir check through it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-31 | 532 → 536 | **worse** by 4 in #1656 (`#flat-t4` 53): imports from the roster's api and library. Its port impl is in `session_roster_port.rs` |

## What would close it

A measured production-line count at or below 500, by moving the worktree scope (key
normalisation and set storage) beside the host scope it extends (one scope-parameterised core),
leaving only the roster dispatch in the parent.
