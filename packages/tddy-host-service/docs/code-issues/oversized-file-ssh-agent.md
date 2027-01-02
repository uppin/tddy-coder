# oversized-file: ssh_agent.rs

**Location:** `packages/tddy-host-service/src/ssh_agent.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1383 (`#flat-deps` 13/15)
**Metrics:** **579 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 579 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 579 | first record; 612 before #1383, -33: the agent-candidate preference moved to `ssh_agent/candidate_preference.rs`. Still over budget |
| 2026-12-28 | 579 | **unchanged** by #1481 (`#flat-ports` 10/16): the uid lookups reach `tddy-daemon-kernel-privilege` instead of the kernel (use-path and doc-comment lines only). Not split: stacked #1488 (kernel-peers) shares the file; still over budget, stays open |
| 2026-12-28 | 579 | **unchanged** by #1488 (`#flat-ports` 16/16): the routing vocabulary and the daemon ids now come from the kernel `:api` (use-path and doc-comment lines only). Still over budget, stays open |
| 2026-12-30 | 579 | **unchanged** by #1599 (`#flat-t4` 29): the probe names the `UserProcesses` port. Still over budget |
| 2027-01-02 | 558 | **narrowed** by #1719 (`#flat-t4` 24b): the `AgentSocketResolver` port moved to `api/agent_sockets.rs`. Still over budget |

## What the tool found

The module holds the ssh-agent probing and key listing of the host service.

## What would close it

A measured count at or below 500, by extracting one more concern into a submodule.
