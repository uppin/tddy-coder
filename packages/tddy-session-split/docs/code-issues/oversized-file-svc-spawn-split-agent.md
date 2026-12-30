# oversized-file: svc_spawn_split_agent.rs

**Location:** `packages/tddy-session-split/src/svc_spawn_split_agent.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1385 (`#flat-deps` 15/15)
**Metrics:** **522 production lines** (counted to the first `#[cfg(test)]` module) · budget 500
**Thresholds breached:** length 522 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 520 | first record; 522 before #1385, which shortened it by 2 while passing the filesystem port |
| 2026-12-28 | 522 | #1462 (`#flat-api` 7/9): +2, and both are line-wrapping — a doc comment and a match guard grew a line each when the session-token paths were rewritten (`tddy_github::` → `tddy_github_session_token::`). No statement added; the split stays this record's |
| 2026-12-30 | 528 → 534 | **worse** by 6: `#flat-t4` 64 — `attached_initial_prompt` takes the session-files port, so rustfmt breaks its call onto six lines. No statement added; still over budget, stays open |
