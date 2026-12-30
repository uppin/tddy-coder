# oversized-file: remote_agent_launch.rs

**Location:** `packages/tddy-agent-launch/src/remote_agent_launch.rs`
**Category:** oversized-file
**Detected:** 2026-11-23 — `/pr-wrap` step 3.5 file-length gate (#1019, `#target-tmux` 1/2); measured
to `mod tests` (an early `#[cfg(test)]` re-export at L31 stops the gate's first-`#[cfg(test)]` count)
**Metrics:** **613 production lines** (623 after #1019) · budget 500 · 1.2× over
**Restructure:** not designed — the target tmux helpers (`remote_agent_tmux_command`,
`target_login_run`, `end_target_tmux_session`) and the start judgement (`judge_the_start`,
`recorded_owner`) are the obvious seams
**Status:** Open — regressed 2026-11-23 (529 → 623 in #1019); split deferred to after `#target-tmux`
lands, because #1020 (`#target-tmux` 2/2) edits the same file — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-11-23 | 529 → 623 | #1019: `RemoteLaunch::tmux`, the tmux command, the tmux pid source in the start judgement, `end_target_tmux_session`. Not split: #1020 edits this file (stack rule) |
| 2026-11-23 | 623 → 613 | #1020: `end_target_tmux_session` delegates to `target_tmux_tab::end_target_tmux_session_named`. Better, not clean |
| 2026-12-03 | 653 → 674 | `fix/remote-session-ssh-key-resolution` (`#target-key` 1/3): `transport_client_from` and the forwarding gate on the client's `SSH_AUTH_SOCK` — the ≈20 the changeset planned and recorded as ⚠ DURING. Not split: the `#target-key` stack's later nodes act on the typed refusal this node's file neighbours |
| 2026-12-09 | 674 → 1068 lines total | #1187 (`#key-unlock` 1/7): `target_login_run` moved out to `tddy-ssh-key` as `login_run` by the restructure engine. The gate's first-`#[cfg(test)]` count for this file reads 32 (the early re-export block at L33 stops it, as recorded above); the file is 1082 lines and still over budget. Not split: the `#key-unlock` stack's later nodes touch its neighbours |
| 2026-12-12 | 667 → 672 | #1222 (`#term-buffer` 4/5): `remote_agent_tmux_command` reuses #1218's session fragment and attaches; the changeset's "net about −5" measured the file *total* (1082 → 1032, the pinning test moved out) — production grew +5 through the new re-export and the rewritten doc comment. Not split: #1223 (`#term-buffer` 5/5) edits this file |
| 2026-12-12 | 672 → 677 | #1223 (`#term-buffer` 5/5): the dropped-client wait prepended to `remote_agent_tmux_command` (the fragment call) with its doc comment rewritten, and the wait's re-export joins the `pub(crate) use` block. Not split — this changeset's verdict: re-measure at wrap, no split; the `#term-buffer` sweep acts on the record after the stack lands |
| 2026-12-12 | 677 → 678 (1037 → 1038 total) | #1225 (`#target-tmux-default` 1/2): the `TmuxNotOnTarget` refusal wording extended to name the opt-out — one Display arm, one line to two. Touched, not grown meaningfully; not split: this PR's own changeset records the deferral (Prerequisites), and the successor #1226 prompts against this refusal |
| 2026-12-18 | 1038 → 1048 total | #1246 (`#session-isolation` 4/5): import and `recorded_owner` adjustments for the `$HOME/.tddy/sessions/<id>/` target pointer; `launch_on_target` untouched. Touched, not grown meaningfully; not split: the dependent #1247 touches this file |
| 2026-12-21 | 697 → 719 | #1272 (`#start-tab` 2/8): re-measured to `mod tests` on the rebased tree (master had reached 697 since the last row). The settling logic lives in the new `remote_agent_launch/launch_call.rs` (36 lines); this file gains the module declaration, the `InteractiveCall` import and two `settle_launch_call` calls in `launch_on_target`. Not split, per that PR's changeset Prerequisites — the standalone node records the growth and leaves the split to its own change. Still over budget, stays open |
| 2026-12-26 | 721 | unchanged (721 → 721): `#flat-deps` 15/15 (#1385) passes the `Fs` port through calls here and did not grow the file |
| 2026-12-28 | 1090 → 1090 total | #1461 (`#flat-api` 6/9): the file and its child test modules (`agent_probe`, `target_tmux_location`, `target_tmux_tab`) switched their `InMemoryShell` imports to the testing part (`tddy-remote-shell-testing`); production code untouched. Touched, unchanged; stays open |
| 2026-12-30 | unchanged | #1601 (`#flat-t4` 46): two paths name `tddy_pty_api`; no line added or removed. Touched, unchanged; stays open |

## What would close it

Move the tmux-on-target command and end into `remote_agent_launch/target_tmux.rs` (beside #1020's
`target_tmux_tab.rs`), and the start judgement into `remote_agent_launch/startup.rs`; parent under 500.
