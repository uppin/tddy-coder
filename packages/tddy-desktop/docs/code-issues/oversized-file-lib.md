# oversized-file: tddy-desktop/src-tauri/src/lib.rs

**Location:** `packages/tddy-desktop/src-tauri/src/lib.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1145 (`#bounds` 13/13), production lines counted before the first `#[cfg(test)]`
**Metrics:** **510 production lines** (503 at this PR's merge-base `origin/feature/app-debug/inspect`) · budget 500 · **1.02× over**
**Thresholds breached:** length 510 > 500
**Restructure:** the desktop's daemon assembly (the `setup` closure's runtime build and roster) and its window/notification surface are the two halves; extract the assembly into a sibling module under `/code-restructuring`, same green before and after
**Status:** Open — this PR grew it +7: the hosted daemon now receives the app debug native evaluator in `start_daemon` (`#app-debug` n5). The node's own code lives in the sibling module `app_debug_evaluator.rs`; only the wiring call touched this file. Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-06 | 493 → 503 (+10) | #1145 (`#bounds` 13/13): the instrumented in-process roster. First record for this file; it crossed the budget in this PR. Deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-07 | 503 → 510 (+7) | #1164 (`#app-debug` 5/5): the native evaluator handed to the hosted daemon. Deferred with the same #bounds sweep node |
| 2026-12-07 | 510 → 510 | the #bounds sweep's turn came (PR #1172) and the split was **refused by the restructure engine at anchor emission**: the two `this_process_os_user` variants under `#[cfg(unix)]`/`#[cfg(not(unix))]` make the item path ambiguous, the `#N` disambiguator exists only for impl blocks, and `anchors --at` resolves by name before it reads a range. `start_daemon`, `exit_on_sigterm` and `stop_daemon` are anchorable and await the operator's decision on moving them without the pair. Not hand-moved per the sweep's execution rules |
