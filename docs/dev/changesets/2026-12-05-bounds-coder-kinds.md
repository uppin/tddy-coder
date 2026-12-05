# 2026-12-05 — A stopped Coder workspace is named as stopped, and followers stop hammering it

**Type:** Fix

`RemoteShellError::Unreachable` carries an `UnreachableKind` — `WorkspaceStopped`, `AuthExpired`,
`VersionMismatch` or `Transport` — classified from the `coder` CLI's words by
`classify_coder_failure` in `tddy-remote-shell`; the first three are terminal. The transcript
follower and the hook-log follower in `tddy-agent-launch` pace their polls and reopens through
`FollowPacing` over `tddy_limits::Backoff` (500 ms / 200 ms base doubling to 30 s, then the
10-minute `PARK_CAP` on a terminal kind), count parked followers on the `coder.parked_followers`
limit, and log the kind once per transition. The detach watcher in `tddy-cli-sessions` jumps to
its 300 s cap on a terminal kind carried through `TmuxUnreachable`, and logs the reason once per
change of reason.

Three files this PR grew while already over the 500-production-line budget are **not** split
here — Deferred to the #bounds sweep node (operator 2026-12-05): `coder.rs` 546 → 549
(`packages/tddy-remote-shell/docs/code-issues/oversized-file-coder.md`), `log_follower.rs`
522 → 536 (`packages/tddy-agent-launch/docs/code-issues/oversized-file-log-follower.md`),
`tmux_reattach.rs` 525 → 534
(`packages/tddy-cli-sessions/docs/code-issues/oversized-file-tmux-reattach.md`).

The shared per-workspace breaker and closing it from the workspace's state remain recorded in
`docs/dev/todo/2026-12-04-coder-breaker-follows-host-roster-state.md`, released by #1122 and
#1123 merging. A hanging `coder ssh` still ends as `TimedOut`; the connect deadline stays with
`docs/dev/todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md`.
