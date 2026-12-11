# 2026-12-11 — Split mount_host.rs once it is back under change pressure

**Category:** Tech debt
**Source:** `/pr-wrap` step 3.5 file-length gate over PR #1197 (`#hard-stop` 4/5),
recorded in `packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md`

`packages/tddy-daemon/src/runtime/mount_host.rs` is at 533 production lines
(budget 500), grown +6 by #1197's freeze-watchdog mount. The split from the code
issue still stands — per-concern modules inside `tddy-daemon`, wiring stays in the
crate — but #1197 does not do it: the growth is six lines, and the stack's top
node (#1199) bases on #1197, so a rename fallout now would cascade through its
diff. Decompose in a follow-up after the `#hard-stop` stack lands.
