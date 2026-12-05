# 2026-12-05 — `restructure anchors` stalls the warm index (ServerStalled, then the daemon dies)

**Category:** Engine defect (`tddy-tools restructure`, warm index daemon)
**Source:** PR #1136 (`#bounds` 4/13) — decomposing `packages/tddy-session-activity/src/codebase_connection.rs` (563 → 592 production lines) at `/pr-wrap` step 3.5.

## What happened

Against a warm index (`eval $(./run-index-daemon | grep '^export ')`, daemon answering, workspace warm), resolving item anchors never returned:

```bash
export TDDY_INDEX_SOCKET=/var/folders/36/3klwpx1s5ng1w20rvvd61whw0000gn/T/tddy-index-2861198209.sock
tddy-tools restructure anchors packages/tddy-session-activity/src/codebase_connection.rs \
  --items DEFAULT_DISCONNECT_DEBOUNCE_MS,codebase_connection_text,away_duration,reason_text,codebase_connection_activity,unreachable_host_activity
# Error: rust-analyzer's answer was unusable: the server stalled: it has said nothing new for 600s
# (stage loading the crate graph; last words: … Roots Scanned: 1183/1185). The server process is
# gone (exit status: signal: 9 (SIGKILL)) — ServerStalled
```

The daemon log shows the request arrived (`anchors arrived … which is already warm`, then `told the server … of 2 file change(s) on disk since its last request`) — the stall followed the file-change notification for the two files edited minutes earlier (`codebase_connection.rs`, `session_deletion.rs`). The run waited the full 600 s silence bound before refusing, and the rust-analyzer process was SIGKILLed in the process.

## Why it matters

`anchors` is the entry point of every engine-driven restructure (`code-restructuring` workflow step 5). A stall here blocks the only sanctioned decomposition path, and the 600 s silence bound makes each retry a ten-minute gamble. The full-workspace load completing (`Roots Scanned: 1183/1185`) followed by silence suggests the stall is after indexing — in the outline/anchor resolution for the requested file — not in the crate-graph load itself.

## Workaround used

None yet: the daemon was restarted (`./run-index-daemon --stop`, fresh start + warm) and the same command retried once. If the retry stalls the same way, the decomposition in #1136 is blocked on the engine and the oversized file stays as an alert-only record until this is fixed.
