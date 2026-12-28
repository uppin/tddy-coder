# crap: serve

**Location:** `packages/tddy-index-daemon/whole/src/serve.rs:32` — `serve`
**Category:** crap
**Detected:** 2026-12-06 by `tddy-tools analyze` (coverage + CRAP), during PR #1155's `/green-yolo` code-issues gate
**Metrics:** CRAP 72 · complexity 8 · 0% in-process coverage · threshold CRAP > 30 (the standard cut-off; this repo sets none) · crate join rate 72.0% (744 / 1033)
**Restructure:** ordinary work — see *What would close it*; no split implied
**Status:** Open — **unclaimed**
**Moved:** 2026-12-28 from `packages/tddy-index-daemon/src/` to the binary\'s wiring part, `packages/tddy-index-daemon/whole/src/`; not re-measured.

## Measurement history

| Run | CRAP | Complexity | Note |
|---|---|---|---|
| 2026-12-06 | 72 | 8 | first detection; pre-existing — PR #1155 did not change this function's body |

## What the tool found

`serve` starts one task per configured transport (TCP, Unix socket, stdio), waits for the first to end or an interrupt, then shuts down transports, flushes plans, stops the language servers and cancels the remaining tasks. It is reached only through `main`'s `Lifetime::Serve` arm.

## Why it matters here

The branches here decide how the process exits and what it tears down. A regression in one arm
(a transport that ends early, a refusal mapped to the wrong exit code) is caught only by the suites
that spawn the binary, and the analyzer cannot see those (below), so the score overstates the risk
but nothing measures what is actually covered.

## What would close it

Two independent parts:

1. **Fix the measurement.** `tddy-code-analysis`'s `capture_one_test` gives each test one fixed
   `LLVM_PROFILE_FILE` (`tddy-coverage-{id}.profraw`, no `%p`), so a test that spawns this crate's
   instrumented binary has the child write the same file as the harness. Use a per-process
   pattern and merge every file of the test; then re-measure — the spawning suites may already
   cover most of it.
2. **If it is still over 30 after that**, move the arm bodies into functions a test can call
   in-process, leaving this function as dispatch.

## Verified by hand

2026-12-06: read the function. The score is real in the sense that no in-process test enters it;
it is overstated in the sense that the daemon suites that dial a spawned daemon (`dual_transport_acceptance`, `spawn_record_acceptance`) run it. The 0% comes from the per-test profile collision above,
not from an absence of tests.
