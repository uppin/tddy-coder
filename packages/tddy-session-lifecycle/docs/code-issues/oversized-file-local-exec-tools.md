# oversized-file: local_exec_tools.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service/local_exec_tools.rs`
**Category:** oversized-file
**Detected:** 2027-01-02 by the `/pr-wrap` step 3.5 file-length gate on `#flat-t4` 39b
**Metrics:** **528 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 528 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2027-01-02 | 499 → 528 | first record; the ports are a struct and the ssh shells may be absent. Split not done: the node adds only injection |

## What would close it

Move `LocalExecToolsPorts` and the routing of a session on an ssh host into a child file beside `user_tool_shells`.
