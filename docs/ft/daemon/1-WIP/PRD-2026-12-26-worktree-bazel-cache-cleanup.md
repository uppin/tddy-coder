# PRD: a removed or cleared worktree takes its Bazel cache with it

**Date:** 2026-12-26
**Type:** Feature change
**Affected features:** [session-worktree-inspector](../../web/session-worktree-inspector.md) (Clear, Delete worktree),
[Bazel guide](../../../dev/guides/bazel.md)

## Background

Bazel keeps one **output base** per workspace path, 10–65 GB each, outside the worktree. Removing a
worktree leaves it behind. Every worktree also shares one **disk cache**, whose own collection runs only
while a Bazel server is idle. With agents building in parallel no server is, and the cache reached
155 GB on a 255 GB host.

## Requirements

1. Clear and Delete worktree, and every session delete or close that removes a worktree, also delete the
   output base of that worktree, on the machine that holds it: the daemon's host, another OS user's home,
   or a session target.
2. A running build is never interrupted. The output base of a busy server is left for a later sweep.
3. An orphan sweep deletes an output base only when its workspace path is gone **and** no Bazel server
   runs on it. The output base of an existing worktree is never swept.
4. The shared disk cache is trimmed **by age** (operator, 2026-12-26): an entry unused for longer than a
   configured age goes; a hit refreshes it. A free-disk floor is an emergency backstop only.
5. The repository cache (downloads) is never touched.
6. The worst case of any of this is a cache miss. A cleanup that fails never fails the removal.

## Acceptance criteria

- [ ] Removing or clearing a worktree deletes its output base and no other
- [ ] The same happens on a session target, through its shell
- [ ] A busy server's output base stays; an orphan's goes once no server runs on it
- [ ] Disk-cache entries older than the configured age go, younger ones stay
- [ ] Below the free-disk floor, everything but the entries in current use goes
