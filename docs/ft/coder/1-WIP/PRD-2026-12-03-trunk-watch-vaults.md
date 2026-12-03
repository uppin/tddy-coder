# The GitHub inbox reads with the project's vault account - PRD

**Date**: 2026-12-03
**Type**: Bug fix
**Streak**: `#pr-groups` 3/5 (standalone)

## Affected Features

- [pr-stacking.md](../pr-stacking.md): the work queue's live PR status and checks (`work_queue_status`,
  `StreamWorkQueueStatus`).
- [pr-stack-live-status.md](../pr-stack-live-status.md): the live status the queue view shows.
- The orchestrator's trunk-commit activity and the session PR tab, which read through the same inbox.

## Summary

On a daemon whose credential vaults are configured, every read through the GitHub inbox for a
project that uses a vault account fails with "no credential vault is available to this session
start". As a result, `pr_status` is null for every work item, the queue shows no checks, and no
trunk commits are announced. After this fix, the inbox reads with the project's vault account the way
`work_pr_read` already does.

## Background

Today's orchestration hit this bug: the queue refresh of a running orchestrator failed for every item.
Code reading shows why:

- The daemon builds its session host and calls `with_trunk_watch` (`tddy-daemon/src/runtime/mount.rs:107`).
  That call stores a **copy** of the host inside the inbox's source
  (`HostTrunkSource { host: self.clone() }`).
- The credential vaults are attached afterwards, in `install_session_host`
  (`mount_host.rs:379`). The copy never sees them and keeps `None`.

`work_pr_read` works because it builds its account access per call from the live host.

## Proposed Changes

### What's Changing

- Reads through the inbox (the trunk watch, the status stream, `work_queue_status`, the PR tab's
  inbox leg) resolve the project's vault token from the vaults the daemon actually holds. This holds
  whatever order the host's builders run in.
- A regression test builds the host in production order, so moving a builder can no longer bring
  the bug back silently.

### What's Staying the Same

- Local `gh` projects are unaffected, as they are today.
- The credential rules are unchanged: the project's account, as `SessionAccountAccess` decides.
- The message for a daemon that really has no vaults is unchanged.

## Impact Analysis

### Technical Impact

`tddy-session-lifecycle` (`svc_trunk_watch_wiring.rs`, `DaemonSessionHost`'s vault field or its
builder order) and `tddy-daemon` (`runtime/mount*.rs`).

### User Impact

Orchestrators see PR status and CI for every queue item again, and trunk-commit activity resumes.

## Implementation Plan

One standalone PR based on `master`.

## Acceptance Criteria

- [ ] A host whose vaults are attached after the trunk watch was installed serves `site_for_session`
      for a vault-account project with that project's token, not "no credential vault is available".
- [ ] The daemon's host assembly, in production order, gives the inbox a vault-backed reader for a
      vault-account project.
- [ ] A daemon with no vaults still answers with the existing "no credential vault" refusal.

## References

### Affected Features (Complete List)

- [pr-stacking.md](../pr-stacking.md), [pr-stack-live-status.md](../pr-stack-live-status.md)

### Related Documentation

- Changeset: `docs/dev/1-WIP/2026-12-03-trunk-watch-vaults.md`
- Related backlog: [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../../../dev/todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md) (reference, not fixed here)
