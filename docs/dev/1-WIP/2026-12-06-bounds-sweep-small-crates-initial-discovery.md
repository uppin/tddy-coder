# Initial discovery: `#bounds` sweep (1 of 3): small crates and metrics

**Date**: 2026-12-06 · **Tree**: `origin/master` `86f52d386`
**Method**: text outlines only. No cargo and no rust-analyzer, because the build slot was held. Anchors,
`check --deep` and the baseline come at execution.

## Collection

```bash
grep -rl '#bounds sweep' packages/*/docs/code-issues/     # 14 records; this PR owns 6
awk '/^[[:space:]]*#\[cfg\(.*test[),]/ {exit} {n++} END {print n+0}' <file>   # /pr-wrap 3.5 counter
```

## Re-measurement

| # | File | Recorded | Master (prod / whole) |
|---|---|---|---|
| 5 | `tddy-metrics/src/lib.rs` | 716 | 716 / 716 |
| 6 | `tddy-remote-shell/src/coder.rs` | 549 | 549 / 663 |
| 7 | `tddy-agent-launch/src/log_follower.rs` | 536 | 536 / 624 |
| 8 | `tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs` | 534 | 534 / 704 |
| 10 | `tddy-daemon/src/runtime/mount.rs` | 515 | 515 / 515 |
| 12 | `tddy-desktop/src-tauri/src/lib.rs` | 503 | 503 / 560 |

None of these files has changed since its record was written.

## Re-measurement at execution (2026-12-07, after rebasing onto master with #1177 + #1168)

| # | File | Recorded | Discovery (86f52d386) | Now (prod / whole) | Changed by |
|---|---|---|---|---|---|
| 5 | `tddy-metrics/src/lib.rs` | 716 | 716 / 716 | 717 / 717 | #1168: `pub mod process_tree;` (+1); new code lives in its own module |
| 6 | `tddy-remote-shell/src/coder.rs` | 549 | 549 / 663 | 549 / 663 | — |
| 7 | `tddy-agent-launch/src/log_follower.rs` | 536 | 536 / 624 | 536 / 624 | — |
| 8 | `tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs` | 534 | 534 / 704 | 534 / 704 | — |
| 10 | `tddy-daemon/src/runtime/mount.rs` | 515 | 515 / 515 | 514 / 514 | #1177: reworked `mount_session_services` inside the `impl` that stays |
| 12 | `tddy-desktop/src-tauri/src/lib.rs` | 503 | 503 / 560 | 510 / 567 | #1160/#1164 (app-debug) grew the window/sign-in helpers between `run` and the daemon-hosting group |

All six planned seams re-checked against current master by outline; each item's moved set is
unchanged in shape. Line numbers below are still the discovery-time ones — anchors are re-emitted at
execution.

## Outlines (top-level item spans, production part)

- **`coder.rs`**: `impl CoderShell` (L141, 253 lines), `impl RemoteShell for CoderShell` (L394,
  156 lines). `coder/` already holds `one_shot.rs`, `remote_group.rs` and `unreachable.rs`.
- **`log_follower.rs`**: the offset-persistence group is `remove_if_present_on` (L50),
  `impl Default for FollowOffset` (L96), `impl FollowOffset` (L106, 92), `write_atomically`
  (L198), ~160 lines in all. The follower and reader functions (`follow`, `follow_polling`,
  `read_stream` …) stay.
- **`tmux_reattach.rs`**: `impl DetachWatch` (L106, 234) stays. The main-exit group is
  `impl TmuxRun` (L346, 46), `classify_ended_main` (L392), `MainExit` (L418),
  `classify_main_exit` (L431), ~99 lines.
- **`runtime/mount.rs`**: `impl BuildContext` (L113, 262) stays. The private free functions from
  L384 to the end are `bsp_session_resolver`, `chat_workspace_roots`, `operator_workspace_roots`,
  `start_watch_waker` and `start_automation_runner`, ~131 lines.
- **desktop `lib.rs`**: `run` (L51, 104) and the window, page and sign-in helpers stay. The daemon
  hosting group runs L280–438: `start_daemon` (92), `this_process_os_user` ×2 (cfg variants),
  `exit_on_sigterm`, `stop_daemon`, ~158 lines in all.
- **metrics `lib.rs`**: the labels and samples group is L131–329 (`*Labels` ×7, their `LabelPairs`
  impls, `RpcDurationBuckets`, `trait LabelPairs`, `Counted<L>`, `SeenGauge<L>`). The limits group
  is L565–659. `DaemonMetrics` (impl 220) and `MetricsServer` stay.

## Engine state

- `#[path]` move defect (`docs/dev/todo/2026-12-05-restructure-move-item-ignores-path-attr.md`):
  **none of these six crates has a `#[path]` module** (`grep -rn '#\[path' packages/<crate>/src`).
  The tddy-agent-launch hits are comments only.
- Anchor stall (`docs/dev/todo/2026-12-05-restructure-anchors-server-stalled.md`): start
  `./run-index-daemon --warm` right before the run, and keep one daemon.

## In-flight overlap

`gh pr diff --name-only` over the open PRs: **#1168 (n17) edits `tddy-metrics/src/lib.rs`**. No
other open PR touches these files.
