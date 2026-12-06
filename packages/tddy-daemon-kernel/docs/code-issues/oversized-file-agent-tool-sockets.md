# oversized-file: agent_tool_sockets.rs

**Location:** `packages/tddy-daemon-kernel/src/agent_tool_sockets.rs`
**Category:** oversized-file
**Detected:** 2026-12-06 — `/pr-wrap` step 3.5 file-length gate on #1145 (`#bounds` 13/13), production lines counted before the first `#[cfg(test)]`
**Metrics:** **512 production lines** (489 at the PR's merge-base `origin/master`) · budget 500 · **1.02× over**
**Thresholds breached:** length 512 > 500
**Restructure:** extract the socket acquisition (`acquire_agent_tool_socket_on`, `bind_embedded_socket_on`, the adoption helpers) into a sibling `agent_tool_sockets/bind.rs` under `/code-restructuring`, same green before and after
**Status:** Open — this PR grew it +23: the `metrics` field (`OnceLock`), `install_metrics`, and the instrumented dispatch in `serve` (`InstrumentedRpcService` under the `agent` listener). Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Lines | Note |
|---|---|---|
| 2026-12-06 | 489 → 512 (+23) | #1145 (`#bounds` 13/13): the metrics field, `install_metrics` and the instrumented dispatch in `serve`. First record for this file; it crossed the budget in this PR. Deferred to the #bounds sweep node (operator 2026-12-05) |
