# 2026-12-26 — `#flat-deps` 15/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 15/15 `fs-agent-launch` (#1385)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-session-activity..HEAD`,
production lines counted to the first `#[cfg(test)]` module

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1385:
within that bound this streak records the growth instead of moving code.
(The files the port grew further were brought back to their starting counts or below by moving a block
into a child module, in #1385 itself.)

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-agent-launch/src/agent_token_renewal.rs` | 575 → 580 | `oversized-file-agent-token-renewal.md` |
| `packages/tddy-session-driver/src/session.rs` | 676 → 681 | `oversized-file-session.md` |
| `packages/tddy-agent-launch/src/opencode_cli_spawn.rs` | 563 → 567 | `oversized-file-opencode-cli-spawn.md` |
| `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` | 539 → 541 | `oversized-file-session-coordinate-handlers.md` |
| `packages/tddy-daemon-rpc/src/exec_tool/ports.rs` | 518 → 519 | `oversized-file-exec-tool-ports.md` |
| `packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs` | 502 → 503 | `oversized-file-project-coordinate-handlers.md` |
| `packages/tddy-session-lifecycle/src/test_util.rs` | 560 → 561 | `oversized-file-test-util.md` |

## What would close it

Each record names its file. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
