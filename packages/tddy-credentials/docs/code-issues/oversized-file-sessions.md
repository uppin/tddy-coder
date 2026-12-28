# oversized-file: sessions

**Location:** `packages/tddy-credentials/src/sessions.rs`
**Category:** oversized-file
**Detected:** 2026-12-21 by `/pr-wrap` 3.5 file-length gate on #1274 (`#vault-prompt` 3/5)
**Metrics:** **500 production lines** (530 on `origin/master`) · budget 500 · closed 2026-12-28
**Thresholds breached:** none — 500 = budget
**Restructure:** not designed — the `SessionVaults` method modules (`open`, `pending`, `prompt_open`) already split by concern; the remainder is the sessions registry core
**Status:** Resolved

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-21 | 504 → 506 (+2) | first detection, at the gate; #1274 adds the `prompt_open` module line (plus its comment), exactly the growth its changeset planned (`sessions.rs` gains its `mod` line only). Over budget on arrival, not by this PR |
| 2026-12-26 | 530 | **worse** by 24 (506 → 530): `#flat-deps` 1/15 (#1371) passes the filesystem port to every `CredentialStore` call (signature growth). Not split: no restructure engine on a Bazel-only host, see the PR |
| 2026-12-28 | 530 → 500 | **closed**: `#flat-api` 3/9 (#1458) moves the session-side values (`VaultState`, `Retained`, `Reset`, `Clock`, `PENDING_LOGIN_LIFETIME`) into the `:api`, landing exactly on the budget |

## What closed it

#1458 moved the session-side values into `tddy-credentials`' `:api` (`api/sessions.rs`); the
registry core that stayed measured 500 production lines — at budget. Record closed at wrap;
the final count is carried in the wrapped changeset entry.
