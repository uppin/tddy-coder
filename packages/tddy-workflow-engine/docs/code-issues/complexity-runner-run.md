# complexity: run

**Location:** `packages/tddy-workflow-engine/src/workflow/flow_runner.rs:39` — `run` (moved from `tddy-graph`)
**Category:** complexity
**Moved:** 2026-12-30 from `packages/tddy-graph/src/runner.rs`, body unchanged
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **116 lines** · **nesting depth 7** · 1 parameters · 9 branch/match lines · 14 early exits
**Thresholds breached:** length 116 > 60; nesting 7 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 116 | 7 | 9 | 14 | first detection |
| 2026-12-30 | 116 | 7 | 9 | 14 | unchanged; moved to `tddy-workflow-engine` with the runner (`#flat-t4` 36) |

## What the tool found

The body is **116 lines**, 1.9x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **9 branch or match lines** and **14 early exits**
(`return` / `?`). Its file is 492 lines total, 157 of them production, across 3 functions.

**How this was found.** `/jev-restructuring` ranked it 22 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.


## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 116 > 60; nesting 7 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
