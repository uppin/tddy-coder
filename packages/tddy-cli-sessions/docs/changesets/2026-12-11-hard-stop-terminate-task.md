# 2026-12-11 — A daemon-stopped main is logged as stopped

**Type:** Fix
**PR:** [#1189](https://github.com/uppin/tddy-coder/pull/1189) (`#hard-stop` 1/5)

`CliSessionManager::mark_main_stopping` records that the daemon is ending the session's main, and
`main_exit.rs` classifies such a main's exit as stopped whatever its status — closing
`docs/dev/todo/2026-11-22-coder-target-stop-reads-exit-code-1.md` (deleted at wrap). File-length note:
`pty_spawn.rs` 530 → 540 production lines, recorded in `docs/code-issues/oversized-file-pty-spawn.md`,
split deferred to a post-stack follow-up.
