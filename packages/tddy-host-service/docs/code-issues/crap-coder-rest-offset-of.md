# crap: offset_of

**Location:** `packages/tddy-host-service/src/coder_rest.rs` — `offset_of`
**Category:** crap
**Detected:** 2026-12-06 by `/analyze-code-issues` (`tddy-tools analyze coverage` + `report`, PR #1126's gate run)
**Metrics:** CRAP 56 = complexity 7 × (1 − coverage)³ + 7 — the function has zero joined coverage; the ±HH:MM branch is entered by no test. Measured with llvm-cov per-test coverage at 72 % join rate (1079/1499 instrumented joined).
**Restructure:** not required — ordinary work: cover the offset paths with unit tests (the `mod tests` in the same file already drives `rfc3339_to_unix_ms`)
**Status:** Open

## Measurement history

| Run | CRAP | Complexity | Coverage | Note |
|---|---|---|---|---|
| 2026-12-06 | 56 | 7 | 0 | first detection, PR #1126 gate run |

## What the tool found

`tddy-tools analyze report` ranks `offset_of` (coder_rest.rs:477 at detection) the package's highest
CRAP: cyclomatic complexity 7 and no test coverage joined to it. Its siblings in the same RFC3339
reader (`rfc3339_to_unix_ms` 7, `date_of` 7, `clock_of` 13) are covered by the file's unit tests;
`offset_of` is not.

## Why it matters here

`offset_of` parses the `±HH:MM` zone suffix of a Coder build deadline. Every fixture in the crate
answers in `Z`, so a malformed or unusual zone (`+05:30`, a non-numeric minute, a bad sign) reaches
production unexercised — the reader's error paths (`Unusable(…)`) and its offset arithmetic are
untested code that decides what a workspace's shutdown time is.

## What would close it

Ordinary work, not a restructure: unit tests in `coder_rest.rs`'s existing test module driving
`rfc3339_to_unix_ms` (its only caller path) with non-UTC offsets — a positive one (`+05:30` shifts
the instant) and the refusal paths (no timezone, bad hour, bad minute). Once covered, CRAP falls to
the complexity floor (7) and this record is deleted at the wrap that closes it.

## Verified by hand

2026-12-06 (PR #1126 gate run): read `offset_of` — 7 decision points, all in the zone-suffix parse;
grepped the package's tests for any `+HH:MM`/`-HH:MM` fixture — none; every workspace fixture
answers `Z` or carries no zone. The tool's zero-coverage join is correct. The function is pre-existing
(#host-roster n3's reader); PR #1126 added only its sibling encoder and did not touch these lines.
