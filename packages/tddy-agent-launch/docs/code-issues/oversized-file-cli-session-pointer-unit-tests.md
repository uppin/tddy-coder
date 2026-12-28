# oversized-file: cli_session_pointer_unit_tests.rs

**Location:** `packages/tddy-agent-launch/src/cli_session_pointer/cli_session_pointer_unit_tests.rs`
**Category:** oversized-file
**Detected:** 2026-12-28 — `/pr-wrap` step 3.5 file-length gate (#1461, `#flat-api` 6/9); measured
by the gate's first-`#[cfg(test)]` count, which reads the whole file: the module is included as a
test module of the `cli_session_pointer` unit, so every line is test code the gate's production
measure counts anyway
**Metrics:** **716 production lines** (716 before this PR) · budget 500 · 1.4× over
**Restructure:** not designed — this is a unit-test suite, and the budget is a non-test-source
metric; the repo's medicine for an oversized test file is a `duplicate-tests`/`misplaced-tests`
review, not a decomposition
**Status:** Open — first detection at 716; this PR touched only its `InMemoryShell` import paths
(test-support → `tddy-remote-shell-testing`) and did not grow it — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-28 | 716 → 716 | #1461 (`#flat-api` 6/9): the suite's `InMemoryShell` imports moved from the crate's `test-support` feature to the testing part (`tddy-remote-shell-testing`). Touched, not grown; no split — a test-suite reorganisation is a review question, not this refactor's |

## What would close it

A `duplicate-tests`/`misplaced-tests` review of the suite: move whole scenario groups into their
own modules if a review finds duplicated stand-ins. A split that merely rearranges an all-test file
does not serve the budget.
