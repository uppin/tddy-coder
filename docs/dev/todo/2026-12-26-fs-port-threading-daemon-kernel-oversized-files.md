# 2026-12-26 — `#flat-deps` 12/15 grew files that were already over budget

**Category:** Deferred from `#flat-deps` 12/15 `fs-daemon-kernel` (#1382)
**Source:** `/pr-wrap` file-length gate, range `feature/flat-deps/fs-workflow-recipes..HEAD`,
production lines counted to the first `#[cfg(test)]`

Passing the `Fs` port on grew these files by five lines or fewer each. None is decomposed in #1382:
under that bound this streak records the growth instead of moving code.

| File | Production lines (before → after) | Record |
|---|---|---|
| `packages/tddy-vm/src/tddy_host.rs` | 522 → 523 | `oversized-file-tddy-host.md` |
| `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs` | 591 → 592 | `oversized-file-pty-spawn.md` |
| `packages/tddy-daemon-auth/src/auth.rs` | 576 → 579 | `oversized-file-auth.md` |
| `packages/tddy-daemon/src/runtime/mount_host.rs` | 554 → 557 | `oversized-file-mount-host.md` |
| `packages/tddy-telegram-control/src/telegram_session_control/chaining_and_listing.rs` | 531 → 534 | `oversized-file-telegram-session-control-chaining-and-listing.md` |
| `packages/tddy-session-split/src/service_util.rs` | 664 → 668 | `oversized-file-service-util.md` |
| `packages/tddy-vm/src/service.rs` | 640 → 644 | `oversized-file-service.md` |

## What would close it

Each record names its file. Decompose with the `code-restructuring` skill in a change of its own, and
reconcile the record at its wrap.
