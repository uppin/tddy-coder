# oversized-file: project_home_watches.rs

**Location:** `packages/tddy-daemon-rpc/src/exec_tool/project_home_watches.rs`
**Category:** oversized-file
**Detected:** 2026-12-08 — `/pr-wrap` step 3.5 file-length gate on #1174 (`#bounds` n15), production lines counted before the first `#[cfg(test)]`
**Metrics:** **509 production lines** (509 at the PR's merge-base `origin/master`) · budget 500 · **1.02× over**
**Thresholds breached:** length 509 > 500
**Restructure:** split by seam under `/code-restructuring` — anchor with `tddy-tools restructure anchors`, never by hand, then prove the seams with `restructure check --deep` against a warm index
**Status:** Open — **unclaimed**; #1174 touched the file (the `daemon_home` move re-pointed a caller) but grew it by zero lines, so the split is the next planner's to take

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-08 | 509 → 509 | #1174 (`#bounds` n15): the `project_home/daemon_home.rs` move re-pointed a caller here; no line added or removed. First record for this file |
| 2026-12-26 | 512 | **worse** by 3 (509 → 512): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
