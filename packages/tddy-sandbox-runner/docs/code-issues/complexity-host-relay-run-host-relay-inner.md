# complexity: run_host_relay_inner

**Location:** `packages/tddy-sandbox-runner/src/host_relay.rs:519` — `run_host_relay_inner`
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **263 lines** · **nesting depth 12** · 5 parameters · 14 branch/match lines · 5 early exits
**Thresholds breached:** length 263 > 60; nesting 12 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 263 | 12 | 14 | 5 | first detection |
| 2026-10-22 | 282 | 12 | — | — | PR #670 (`#provider-route` 9/9): +19 (fn line to closing brace) — the reader's sender is a `WeakSender`, upgraded at the RPC and tunnel arms (two `let … else { continue }`), the two answer sends through `send_if_open`. Nesting unchanged; branches and exits not re-derived |
| 2026-10-25 | 284 | 12 | — | — | **worse** by 2 in PR #762 (`#term-snapshot` 3/4): the reader routes `TerminalOutput` and the new `TerminalResized` arm through `JailTerminalRoute` (outside the function), so the loop gains one arm and a struct literal in place of two `let`s. Deferred with the developer's consent (code issues may be deferred in `#term-snapshot`) |
| 2026-11-02 | 301 | 12 | — | — | **worse** by 17 in PR #792 (`#agent-tools` 3/12): the `TunnelOpen` arm refuses an undeclared host before `spawn_tunnel` (one `if let Err … continue`). Nesting unchanged. Deferred: stack-shared file |
| 2026-12-28 | 301 | 12 | — | — | #1476 (`#flat-ports` 6/16): touched by it and **unchanged by it** — the stale `tddy-discovery` dependency was deleted from the package; in this file only the comment above the dispatch that named it was rewritten (the function now stands at `:596`, fn line to closing brace `:896` = 301). Not restructured: the dependent node #1486 (`discovery-ports`) also touches this file |

## What the tool found

The body is **263 lines**, 4.4x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **14 branch or match lines** and **5 early exits**
(`return` / `?`). Its file is 939 lines total, 939 of them production, with **no `#[cfg(test)]` block**, across 19 functions.

**How this was found.** `/jev-restructuring` ranked it 34 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.
With no unit test in the file, nothing catches a behaviour change made while restructuring it.

## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 263 > 60; nesting 12 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.
