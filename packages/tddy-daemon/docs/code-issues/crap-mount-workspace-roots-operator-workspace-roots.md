# crap: operator_workspace_roots

**Location:** `packages/tddy-daemon/src/runtime/mount/workspace_roots.rs` — `operator_workspace_roots`
(reached through the `chat_workspace_roots` closure in the same module)
**Moved:** 2026-12-07 — the `#bounds` sweep split `runtime/mount.rs`; the function moved (body
byte-identical) to `runtime/mount/workspace_roots.rs`. Renamed per the deferred-work rule: the
finding is elsewhere, not gone.
**Category:** crap
**Detected:** 2026-12-04 by `tddy-tools analyze` (coverage + CRAP) during PR #1120's wrap
**Metrics:** CRAP 56 · complexity 7 · partially uncovered (the error paths — an unmapped GitHub user,
an unresolvable sessions base, an invalid session id segment — have no test driving them)
**Restructure:** ordinary work — cover the refusal paths with a test; no split implied
**Status:** Open — **unclaimed**

## Measurement history

| Run | CRAP | Complexity | Note |
|---|---|---|---|
| 2026-12-04 | 56 | 7 | first detection — coverage run over `tddy-daemon` (342 tests captured, join 72%) during PR #1120's wrap scan; the PR itself touched only `mount.rs`'s `restore_kept` call, ~120 lines above |
| 2026-12-07 | 56 | 7 | re-measured by hand after the `#bounds` sweep split: the body moved byte-identical to `runtime/mount/workspace_roots.rs`, so the numbers carry over unchanged (no fresh coverage run — the move is behaviour-preserving and the full CRAP re-run is CI-sized) |

## What the tool found

`tddy-tools analyze coverage --path packages/tddy-daemon` + `analyze report`: CRAP 56 for
`operator_workspace_roots` (complexity 7, `CRAP = complexity² × (1 − coverage)³ + complexity`), the
highest score in the crate's `runtime/` mount code; the closure `chat_workspace_roots` wraps it in
scores 42 for the same reason. Join rate for the run: 72% (1 146 matched / 1 592 instrumented).

## Why it matters here

The function decides where a model chat may run an assistant's tools for the operator holding a
token; every refusal branch in it (unauthenticated token, GitHub user not mapped to an OS user,
unresolvable sessions base) is a security-relevant refusal, and none is under test — a refactor of
the resolver chain could silently weaken one without a test noticing.

## What would close it

A unit/integration test that drives the closure through each refusal path and one happy path —
ordinary test work, not a restructure.

## Verified by hand

2026-12-04 — read `mount.rs:300-360`: the closure and the function are as measured; the PR that
detected it (#1120) added the `restore_kept` call higher in the same file and did not touch these
functions; the finding is pre-existing.
