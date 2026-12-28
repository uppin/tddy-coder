# complexity: assert_segmented_echo

**Location:** `packages/tddy-e2e/screen/src/screen_parser.rs:197` — `assert_segmented_echo`
**Moved:** 2026-12-27 by `#e2e-rigs` 4/6 (#1470), from `packages/tddy-tui-testkit/src/screen_parser.rs:192`
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **116 lines** · **nesting depth 3** · 6 parameters · 10 branch/match lines · 0 early exits
**Thresholds breached:** length 116 > 60; parameters 6 > 5 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 116 | 3 | 10 | 0 | first detection |
| 2026-12-27 | 116 | 3 | 10 | 0 | unchanged: the function moved as it was (#1470) |

## What the tool found

The body is **116 lines**, 1.9x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **10 branch or match lines** and **0 early exits**
(`return` / `?`). Its file is 307 lines total, 307 of them production, with **no `#[cfg(test)]` block**, across 5 functions.

**How this was found.** `/jev-restructuring` ranked it 71 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.
With no unit test in the file, nothing catches a behaviour change made while restructuring it.

## What would close it

Deletion, once `livekit_terminal_rpc` in `packages/tddy-livekit-compat-tests` no longer calls it: that suite is its only
caller, and nothing uses `SegmentedEchoFailureStyle::Grpc` since #1470. Until then:

Bring it under the `/analyze-clean-code` thresholds — length 116 > 60; parameters 6 > 5 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
