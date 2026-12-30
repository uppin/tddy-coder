# oversized-file: acp_service.rs

**Location:** `packages/tddy-model-registry/src/acp_service.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1383 (`#flat-deps` 13/15)
**Metrics:** **662 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 662 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 662 | first record; 657 before #1383, +5 (the filesystem port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 662 → 662 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |
| 2026-12-28 | 662 → 662 | #1472 (`#flat-ports` 2/16): touched and **unchanged** by it — the `SessionUserResolver` `use` path switches to the kernel's `:api` (`tddy_daemon_kernel_api`). Still over budget, stays open |
| 2026-12-28 | 662 → 672 | **worse** by 10: `#flat-ports` 14/16 (#1486), the chat-completions port is threaded through the ACP service's construction and stream loop (P211). Not split: a no-behaviour-change refactor node does not restructure its callers. Still over budget, stays open |
| 2026-12-30 | 672 → 680 | **worse** by 8 in #1594 (`#flat-t4` 31): the `ExecTools` port is threaded through the service's construction and stream context. Split deferred: [the todo entry](../../../../docs/dev/todo/2026-12-30-exec-tools-injection-grew-oversized-files.md) |

## What the tool found

The module holds the model registry's ACP agent service: opening a session, serving its stream and running its tools.

## What would close it

A measured count at or below 500, by extracting one concern (session opening, or the stream loop `complexity-acp-service-serve-stream.md` records) into a submodule.
