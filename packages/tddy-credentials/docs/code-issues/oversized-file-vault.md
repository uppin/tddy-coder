# oversized-file: vault.rs

**Location:** `packages/tddy-credentials/src/vault.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1371 (`#flat-deps` 1/15)
**Metrics:** **542 production lines** (603 on `origin/master`) · budget 500
**Thresholds breached:** length 542 > 500
**Restructure:** not designed
**Status:** Open — partially fixed by #1458 (603 → 542)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 603 | first record; better by 13 in #1371 (616 → 603), still over |
| 2026-12-28 | 542 | **better** by 61: `#flat-api` 3/9 (#1458) moves `VaultError`, `MAX_PASSPHRASE_CHARS` and `UnlockKey` (its wire form, hex encoding included) into the `:api`; the slot operations, file format and record operations remain |

## What the tool found

The module holds the credential vault: the sealed file, its unlock slots and record operations.

## What would close it

A measured count at or below 500 — 42 more production lines to move out; the record and
session-side values are gone, so what remains is vault-side (slots, seals, store operations).
