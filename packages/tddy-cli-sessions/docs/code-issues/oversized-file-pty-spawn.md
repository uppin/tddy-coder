# oversized-file: pty_spawn

**Location:** `packages/tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs`
**Category:** oversized-file
**Detected:** 2026-12-11 by `/pr-wrap` 3.5 file-length gate
**Metrics:** 530 → 540 production lines (+10 by `#hard-stop` 1/5, PR #1189: the
main-stopping mark lookup)
**Restructure:** required — a split of the spawn paths from the main-lifecycle helpers,
a `/code-restructuring` job of its own
**Status:** Open

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-11 | 530 → 540 | first detection, at the gate; #1189 grew it by 10 lines |

## What the tool found

The `/pr-wrap` 3.5 gate counts non-test production lines over the PR range (`git diff
--name-status -M <merge-base>..HEAD`, lines before the first `#[cfg(test)]`). The file was
already at 530 lines before this PR.

## What would close it

A deliberate split of the spawn paths from the main-lifecycle helpers. Deferred here by
the standing instruction for this work item: no restructuring or file splits — record
deferrals instead (see `oversized-file-sessions-drawer-screen.md` in
`tddy-session-web`). Defer to a follow-up branch after the `#hard-stop` stack lands.

## Verified by hand

2026-12-11 — measured directly at the gate (command above). Not re-derived by an
analyzer.
