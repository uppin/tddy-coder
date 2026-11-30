# oversized-file: start_ledger.rs

**Location:** `packages/tddy-tool-engine/src/start_ledger.rs`
**Category:** oversized-file
**Detected:** 2026-11-30 — `/pr-wrap` step 3.5 file-length gate on `fix/remote-call-needs-authentication`, production lines counted to the first `#[cfg(test)]`
**Metrics:** **531 production lines** · budget 500 · **1.06× over**
**Thresholds breached:** length 531 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seams are a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-11-30 | 531 | first detection. Was 475 at the stack's base; #1083 grew it by 56 with the attention hook (`StartAttention`, `with_attention`, the `needs_authentication` call in `record_until_end`), the `StartNeedsAuthenticationRecord` fields on `StartLedgerRecord` and the `Ending::Failed` error-kind assignment — the needs-authentication recording the changeset planned. A parent of the stack (fix/remote-call-visibility-and-cleanup) also touches this file, so the split is deferred to a follow-up branch after the stack lands |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the recording loop: `Ending`, `ending_of_result`, `apply_ending`, `record_until_end`, `persist_progress` (~150) into a `start_ledger/record.rs` beside `remote_calls.rs` and `progress_fold.rs` | the record types and the ledger's open/recover |

Prove the seam with `restructure check --deep` before applying it.
