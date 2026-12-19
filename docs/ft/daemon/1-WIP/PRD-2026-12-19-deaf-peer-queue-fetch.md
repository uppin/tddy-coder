# PRD — Work-queue fetches time out and never prompt

**Date**: 2026-12-19
**PRD Type**: Bug Fix
**Streak**: `#deaf-peer` 5/5 (stack `git-runner`: n1 · **n5**)

## Affected features

- [background-tasks.md](../background-tasks.md) — the work queue's commit-flow and chain-health reads
- [clone-ssh-passphrase.md](../clone-ssh-passphrase.md) — a locked key fails readably, never on a tty

## Summary

2026-12-19: 22 `git fetch origin --prune --quiet` processes from the work queue's commit-flow reads
hung for hours on a locked SSH key. They run on the blocking pool, so they did not freeze async
workers, but each held a thread and its RPC forever: the queue's git builds a bare
`git` command with no prompt suppression, no batch mode and no bound.

## Proposed changes

- The work queue's fetches (`CommitFlow::fetch`, the pull/rebase `fetch_ref`) run through the bounded
  remote-git runner n1 introduces: batch-mode ssh, own session, null stdin, killed at
  `git.network_timeout_secs`.

## Acceptance criteria

- [ ] A commit-flow fetch from a remote that never answers fails at the bound, naming it
- [ ] A single-ref fetch from a remote that never answers fails at the bound
- [ ] Queue fetches run ssh in batch mode
