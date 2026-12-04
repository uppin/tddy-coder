# A session room over a folder that is not a git repository stops running git on it - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 3/13 (`feature/bounds/home-snapshot`)

## Affected Features

- [docs/ft/daemon/session-room.md](../session-room.md) — worktree measurement of the room's checkout

## Summary

When a session room's local checkout exists but is not a usable git checkout — typically a
project-home `homes/<id>` worktree whose `.git` file points at a pruned `.git/worktrees/<name>` — the
room's first measurement says so (`Measurement::NotARepository`, logged once with the path and why) and
the poll stops measuring git while it keeps
broadcasting the session's agent activity. It no longer runs five failing git commands every 2 s, and it no longer
retries seeding the uncommitted state. A checkout that is a repository behaves as today.

## Background

2,915 snapshot ticks in the 2026-12-04 Desktop log each ran `rev-parse HEAD`, `rev-parse --abbrev-ref
HEAD`, `diff --numstat HEAD`, `status --porcelain` and `rev-parse --absolute-git-dir`, all failing, in
`.worktrees/<id>/homes/<id>`. `LocalCheckout::measure` only checks that the directory exists; the
snapshot code treats failure as "empty, try next tick" by design.

## Proposed Changes

### What's Changing

- `tddy-daemon-livekit`: `LocalCheckout::measure` detects a checkout with no usable git dir (no `.git`,
  or a `.git` file naming a missing gitdir) before running git, and reports `NotARepository`; the poll
  stops on it; `seed_uncommitted_state` is not retried after a definite "no git dir".

### What's Staying the Same

- Measurement of real repositories, the 2 s cadence, `GetWorktreeSnapshot`, a missing directory → `Gone`.

## Impact Analysis

### Technical Impact

`tddy-daemon-livekit` (reusing `tddy_core::git_head::git_dir_of`). No proto change.

### User Impact

None visible; less CPU and log noise for project-home sessions with a pruned home worktree.

## Implementation Plan

One PR with tests over temp directories.

## Acceptance Criteria

- [ ] A room over a plain directory measures it once as not a repository and runs no git command on later ticks; it still opens and still broadcasts agent activity.
- [ ] A room over a linked worktree whose gitdir was pruned does the same, and the log names the missing gitdir.
- [ ] A room over a real repository keeps measuring and announcing changes.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-home-snapshot.md` (changeset)
