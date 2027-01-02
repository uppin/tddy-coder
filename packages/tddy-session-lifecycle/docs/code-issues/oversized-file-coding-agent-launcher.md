# oversized-file: coding_agent_launcher.rs

**Location:** `packages/tddy-session-lifecycle/src/coding_agent_launcher.rs`
**Category:** oversized-file
**Detected:** 2027-01-02 by the `/pr-wrap` step 3.5 file-length gate on `#flat-t4` 39b
**Metrics:** **505 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 505 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2027-01-02 | 497 → 505 | first record; the headless wiring is given its git. Split not done: the node adds only injection |

## What would close it

Move the headless wiring into `coding_agent_launcher/`, beside `headless`.
