# oversized-file: sessions

**Location:** `packages/tddy-credentials/src/sessions.rs`
**Category:** oversized-file
**Detected:** 2026-12-21 by `/pr-wrap` 3.5 file-length gate on #1274 (`#vault-prompt` 3/5)
**Metrics:** **506 production lines** (504 on `origin/master`) · budget 500 · 1.01× over
**Thresholds breached:** length 506 > 500
**Restructure:** not designed — the `SessionVaults` method modules (`open`, `pending`, `prompt_open`) already split by concern; the remainder is the sessions registry core
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-21 | 504 → 506 (+2) | first detection, at the gate; #1274 adds the `prompt_open` module line (plus its comment), exactly the growth its changeset planned (`sessions.rs` gains its `mod` line only). Over budget on arrival, not by this PR |
| 2026-12-26 | 530 | **worse** by 24 (506 → 530): `#flat-deps` 1/15 (#1371) passes the filesystem port to every `CredentialStore` call (signature growth). Not split: no restructure engine on a Bazel-only host, see the PR |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git
diff --name-status -M origin/master..HEAD`, lines before the first `#[cfg(test)]`, which sits at
line 507). The file was already at 504 lines before this PR and now stands at 506.

## Why it is not split in #1274

The +2 is the planned `mod prompt_open;` seam, and the file was over budget before this PR
through no growth of it. Successors n4/n5 work the vault/session flows this file homes; the
split is deferred to a follow-up after the `#vault-prompt` stack lands.

## What would close it

A measured production-line count at or below 500, by extracting a further `SessionVaults`
concern into its own submodule, after the stack lands.
