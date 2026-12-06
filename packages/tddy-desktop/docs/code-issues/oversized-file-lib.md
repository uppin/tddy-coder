# oversized-file: tddy-desktop/src-tauri/src/lib.rs

**Location:** `packages/tddy-desktop/src-tauri/src/lib.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1145 (`#bounds` 13/13), production lines counted before the first `#[cfg(test)]`
**Metrics:** **503 production lines** (493 at the PR's merge-base `origin/master`) · budget 500 · **1.006× over**
**Thresholds breached:** length 503 > 500
**Restructure:** the desktop's daemon assembly (the `setup` closure's runtime build and roster) and its window/notification surface are the two halves; extract the assembly into a sibling module under `/code-restructuring`, same green before and after
**Status:** Open — this PR grew it +10: the in-process roster is now built as an `Arc<dyn RpcService>` and wrapped with `InstrumentedRpcService` under the `desktop` listener when the runtime built a registry. Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-06 | 493 → 503 (+10) | #1145 (`#bounds` 13/13): the instrumented in-process roster. First record for this file; it crossed the budget in this PR. Deferred to the #bounds sweep node (operator 2026-12-05) |
