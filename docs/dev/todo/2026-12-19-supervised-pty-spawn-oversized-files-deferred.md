# 2026-12-19 — Oversized files grown by supervised PTY spawn (#1253), splits deferred

**Category:** Deferred from `#supervised-rpi5` 5/5 (#1253)
**Source:** `/pr-wrap` step 3.5 file-length gate on PR #1253
**Status:** Open — split deferred by the operator, 2026-12-19 (PR #1253 wrap)

PR #1253 grew four non-test source files at or past the 500-production-line
budget (measured to the first `#[cfg(test)]`). None is split here: the PR is
the tip of the `#supervised-rpi5` stack, and a split now cascades through the
nodes below it.

| File | Before → after | Record |
|---|---|---|
| `packages/tddy-pty/src/runtime.rs` | 529 → 683 (+154: `adopt_with_exit_hook` + adopted-master plumbing) | [oversized-file-runtime.md](../../packages/tddy-pty/docs/code-issues/oversized-file-runtime.md) |
| `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` | 540 → 615 (+75: supervised cross-user PTY routing) | [oversized-file-pty-spawn.md](../../packages/tddy-cli-sessions/docs/code-issues/oversized-file-pty-spawn.md) |
| `packages/tddy-agent-launch/src/spec_launch.rs` | 434 → 520 (+86: `resolve_for_user`; pushed past budget by this PR) | [oversized-file-spec-launch.md](../../packages/tddy-agent-launch/docs/code-issues/oversized-file-spec-launch.md) |
| `packages/tddy-daemon/src/runtime/mount_host.rs` | 539 → 543 (+4: `SpawnBackendChoice` wiring) | [oversized-file-mount-host.md](../../packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md) |

**Why deferred:** operator decision recorded at the PR #1253 wrap — keep growth
minimal inside the stack tip, split on a follow-up branch after the
`#supervised-rpi5` stack lands. Three of the four files were already over
budget before this PR; `spec_launch.rs` is the one this PR pushed past it.

**What would close it:** a deliberate per-file split (see each record's
`## What would close it`), then deleting this entry at that wrap.

Note on method: the gate counts production lines, not `wc -l` totals. Four
other files this PR touched exceed 500 `wc -l` lines but stay under 500
production lines (large `#[cfg(test)]` modules) and carry no record:
`policy.rs` (471), `server.rs` (435), `cli_session_manager.rs` (246),
`tmux.rs` (50). `Cargo.lock` (19,115 lines) is generated and out of scope.
