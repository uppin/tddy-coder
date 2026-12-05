# complexity: run

**Location:** `packages/tddy-livekit/src/participant/serve.rs:19` — `run`
**Moved:** 2026-10-22 — by `#satellite` 16/16 (the sweep), unchanged in length and shape, into its own module.
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **198 lines** · **nesting depth 7** · 1 parameters · 13 branch/match lines · 0 early exits
**Thresholds breached:** length 198 > 60; nesting 7 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**. Deferred to the #bounds sweep node (operator 2026-12-05)
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 198 | 7 | 13 | 0 | first detection |
| 2026-12-05 | 198 | 7 | 13 | 0 | re-measured at #1142 wrap: unchanged (`run` spans `participant/serve.rs:19–217`); this PR touched the body (per-peer reassembler forget) without growing it. Deferred to the #bounds sweep node (operator 2026-12-05) |

## What the tool found

The body is **198 lines**, 3.3x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **13 branch or match lines** and **0 early exits**
(`return` / `?`). Its file is 1014 lines total, 955 of them production, across 18 functions.

**How this was found.** `/jev-restructuring` ranked it 11 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.


## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 198 > 60; nesting 7 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
