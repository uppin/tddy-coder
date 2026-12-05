# 2026-12-05 — A stopped Coder workspace is named as stopped, and followers stop hammering it

**Type:** Fix

Both file followers pace through `follow_pacing::FollowPacing` over `tddy_limits::Backoff`:
the polling transcript follower backs off from 500 ms to 30 s while its target is unreachable
(`file_size` surfaces the error instead of swallowing it), the streaming hook-log follower
reopens on the same policy from 200 ms, and either parks at the 10-minute `PARK_CAP` on a
terminal `UnreachableKind`, counted on the `coder.parked_followers` limit and logged once per
transition. Final measurement: `src/log_follower.rs` is 536 production lines (522 before this
PR) — over the 500 budget, not split here: Deferred to the #bounds sweep node (operator
2026-12-05); see `docs/code-issues/oversized-file-log-follower.md`. (tddy-agent-launch)
