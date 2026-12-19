# complexity: run

**Location:** `packages/tddy-livekit/src/participant/serve.rs:35` — `run`
**Moved:** 2026-10-22 — by `#satellite` 16/16 (the sweep), unchanged in length and shape, into its own module.
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **122 lines** (was 198) · **nesting depth 7** (unchanged) · 1 parameters · 13 branch/match lines · 0 early exits
**Thresholds breached:** length 120 > 60; nesting 7 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — partially fixed (length 198 → 120 in #1173, `#bounds` sweep 2/3; nesting unchanged — see below) — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 198 | 7 | 13 | 0 | first detection |
| 2026-12-05 | 198 | 7 | 13 | 0 | re-measured at #1142 wrap: unchanged (`run` spans `participant/serve.rs:19–217`); this PR touched the body (per-peer reassembler forget) without growing it. Deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-08 | 198 → 120 | 7 | 13 | 0 | #1173 (`#bounds` sweep 2/3): five engine extractions (`spawn_codex_oauth_watch`, `spawn_projects_registry_watch`, `on_participant_connected`, `on_participant_disconnected`, `on_data_participant_present`); 58 tests green before and after. The `DataReceived` dispatch tail was refused by rust-analyzer (the reassemble guard's `continue` above it makes the only candidate range the arm's tail expression, which the assist will not extract), so the participant match and its guards remain — nesting unchanged |
| 2026-12-19 | 120 → 122 | 7 | 13 | 0 | #1258 (#deaf-peer 2/5): +2 (the `watch_events` call and the per-event `BusyGuard` line); event naming and the receiver swap live in helpers (`event_kind`, `watch_events`) outside `run` |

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

The remainder is the `DataReceived` arm's participant match and its `continue` guards
(`topic.as_deref()` check, the buffering branch, the reassemble guard) — nesting 7, ~55 of `run`'s
120 lines. `extract_method` cannot cut them: every range containing a guard's `continue` is
refused, and the ranges between the guards end at the arm's tail expression, which the assist
offers only extract-variable on. Closing it therefore needs a **consented hand reshape of the
guards** (e.g. returning a small enum from a helper instead of `continue`-ing) — an operator
decision, recorded as such in #1173's changeset after the engine's five extractions landed.

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
