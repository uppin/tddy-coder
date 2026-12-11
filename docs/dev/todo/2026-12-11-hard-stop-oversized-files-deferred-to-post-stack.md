# 2026-12-11 — Oversized files grown by #1189, split deferred to post-stack

**Category:** Future enhancement
**Source:** `/pr-wrap` 3.5 file-length gate on PR
[#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5).
**Status:** Open — deferred, not forgotten. Splitting now would cascade conflicts
through n2–n5, which touch the same files; the stack's top node owns the sweep
decision for the backlog delta.

Files already at or over the 500-production-line budget that #1189 grew:

| File | Was → Now | + | Why deferred |
|---|---|---|---|
| `packages/tddy-agent-launch/src/svc_signal_delete_session.rs` | 541 → 680 | +139 | n2/n3 own deltas touch it — split cascades through their diffs |
| `packages/tddy-session-lifecycle/src/test_util.rs` | 531 → 544 | +13 | n2's own delta touches it |
| `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` | 530 → 540 | +10 | standing no-split instruction for this work item |
| `packages/tddy-session-web/src/SessionMainPane.tsx` | 510 → 512 | +2 | standing no-split instruction |
| `packages/tddy-session-web/src/SessionsDrawerScreen.tsx` | 592 → 593 | +1 | standing no-split instruction |
| `packages/tddy-rust-typescript-tests/gen/session_pb.ts` | 3622 → 3685 | +63 | generated output — never split by hand |

Records: `packages/*/docs/code-issues/oversized-file-<slug>.md` in
`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-cli-sessions`, and
`tddy-session-web` (new files, plus a new measurement row on the existing
drawer-screen record).

**What remains.** A follow-up branch after the `#hard-stop` stack lands, splitting
each file per its record's **What would close it**, bottom-up.
