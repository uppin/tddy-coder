# oversized-file: svc_host_builders.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/svc_host_builders.rs`
**Category:** oversized-file
**Detected:** 2026-12-31 by the `/pr-wrap` step 3.5 file-length gate on #1635 (`#flat-t4` 23b)
**Metrics:** **510 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 510 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-31 | 489 → 510 | first record; the two worktree builders and the accessor that refuses by name. Split not done: the node adds only injection |

## What would close it

Move the worktree builders into `svc_host_builders/`, beside `stores` and `svc_git_port_builders`.
