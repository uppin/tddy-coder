# oversized-file: engine

**Location:** `packages/tddy-credential-sync/src/engine.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 by the `/pr-wrap` step 3.5 file-length gate on #1458 (`#flat-api` 3/9)
**Metrics:** **529 production lines** (529 on `origin/master` — unchanged by #1458) · budget 500
**Thresholds breached:** length 529 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 529 | first record; over budget on arrival — #1458 touched the file only through its `use` paths (`tddy_credentials_api::api::…`) and its doc links, and grew it by nothing |

## What the tool found

The module holds the sync engine: advertisement, publish, receive, admission bookkeeping and
reconciliation over the wire entries, plus the private wire mirrors that seal and open them.

## What would close it

A measured count at or below 500, by extracting one concern (for example the wire mirrors or the
reconciliation step) into its own submodule.
