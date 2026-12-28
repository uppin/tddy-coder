# complexity: terminal/terminal_capture `feed`

**Location:** `packages/tddy-task/terminal/src/terminal_capture.rs:542` — `feed`
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **54 lines** · **nesting depth 5** · 1 parameters · 9 branch/match lines · 1 early exits
**Thresholds breached:** nesting 5 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Moved:** 2026-12-28, PR #1471 (`#flat-ports` 1/16): the file left `packages/tddy-task/src/terminal_capture.rs` for the new `tddy-task-handle` library part; `feed` is byte-identical, now at line 542. The finding is elsewhere, not gone
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 54 | 5 | 9 | 1 | first detection |
| 2026-10-25 | 54 | 5 | 9 | 1 | **unchanged** in PR #760 (`#term-snapshot` 1/4), which widened the sniffer: the new keypad and DECSCUSR events went into `escape_event` and `finish_csi` beside `feed` rather than into it. Length and depth re-measured equal to `origin/master` |
| 2026-12-13 | 54 | 5 | 9 | 1 | **unchanged** in #1230 (`#term-scroll` 2/2): the new `window_start_offset` method landed beside `replay_from`, and the window scan itself went into `terminal_capture/paging.rs`; `feed` is byte-identical to master |
| 2026-12-28 | 54 | 5 | 9 | 1 | **moved** in #1471 (`#flat-ports` 1/16) with its byte-identical file to `packages/tddy-task/handle/src/terminal_capture.rs` (line 505 → 542). The finding is elsewhere, not gone |
| 2026-12-28 | 54 | 5 | 9 | 1 | **moved** in #1487 (`#flat-ports` 15/16) to `packages/tddy-task/terminal/src/terminal_capture.rs`, line 542; unchanged |

## What the tool found

The body reaches **nesting depth 5**, 1.2x the depth at which `/analyze-clean-code` says a function must be refactored. Depth, not length, is the dominant defect here: at depth 5 a reader tracking one branch is holding 4 enclosing conditions that the indentation alone no longer makes visible.

The function carries **9 branch or match lines** and **1 early exits**
(`return` / `?`). Its file is 482 lines total, 482 of them production, with **no `#[cfg(test)]` block**, across 19 functions.

**How this was found.** `/jev-restructuring` ranked it 39 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.
With no unit test in the file, nothing catches a behaviour change made while restructuring it.

## What would close it

Bring it under the `/analyze-clean-code` thresholds — nesting 5 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
