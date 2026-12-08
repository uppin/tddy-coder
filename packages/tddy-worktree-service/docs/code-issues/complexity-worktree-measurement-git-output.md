# complexity: git_output

**Location:** `packages/tddy-worktree-service/src/worktree_measurement.rs:125` — `git_output`
**Moved:** 2026-12-08 — the record follows the symbol. The function left `session_room.rs` for `tddy_worktree_service::worktree_measurement` in #635 (`#satellite` 13/13, 2026-10-21), which never renamed this record; #1173's wrap (`#bounds` sweep 2/3) reconciles the location and the package. The function itself did not move in #1173.
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **84 lines** · **nesting depth 3** · 4 parameters · 6 branch/match lines · 3 early exits
**Thresholds breached:** length 84 > 60 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 84 | 3 | 6 | 3 | first detection |

## What the tool found

The body is **84 lines**, 1.4x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **6 branch or match lines** and **3 early exits**
(`return` / `?`). Its file is 3011 lines total, 2857 of them production, across 50 functions.

**How this was found.** `/jev-restructuring` ranked it 52 of 3,503 production units by
semantic shape (Jev classified it `unsure`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.


## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 84 > 60 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
