# oversized-file: `packages/tddy-daemon/src/runtime/mount_host.rs`

**Location:** `packages/tddy-daemon/src/runtime/mount_host.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 by `/pr-wrap` step 3.5 file-length gate
**Metrics:** 500 production lines (499 at the merge-base) — measured `awk '/#[cfg(.*test/{exit}{n++}END{print n}'` over the whole PR range `origin/feature/host-roster/coder-schedule...HEAD`
**Restructure:** required — split the per-service mount stages (`open_served`'s shared construction, the host/worktree mount builders) into sibling modules under `runtime/mount_host/`, `/code-restructuring` territory
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-06 | 500 (was 499) | #1127 (`#host-roster` 8/10) grew it by exactly one line: `session_notification_bus: Arc::clone(&shared.session_notification_bus)` in the `HostRosterWiring` construction |

## What the tool found

The file sat at 499 production lines — one under the budget — and #1127's one-line wiring addition
pushed it to exactly 500.

## Why it matters here

`mount_host.rs` is the stage where every host-adjacent service is constructed and handed to the
next; it sits at the budget with no room, so the next roster or worktree node grows it over
immediately.

## What would close it

A `/code-restructuring` split of the mount stages. Deferred **by operator instruction** in #1127's
wrap ("no code restructuring or large-file split — write a deferral record instead") — a one-line
deferral with the split recorded, not a refactor trigger. The next node that adds wiring here takes
the split with it.

## Verified by hand

2026-12-06 — counted at HEAD (`a39a04572`) and at the merge-base (`53e377307`); the delta is the
single bus field line named above.
