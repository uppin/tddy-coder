# 2026-12-30 — A worktree-service interface for filesystem space, result streams, branch intent and removal

**Type:** Refactor

PR #1588 (`#flat-t4` 23) cuts the allowlist rows `P187` (`tddy-host-roster`), `P195`
(`tddy-host-service`), `P271` (`tddy-session-agents`) and `P335` (`tddy-session-split`), each an edge
to `tddy-worktree-service`.

- `packages/tddy-worktree-service/api` holds `stream::MpscResultStream`, `branch_intent`,
  `filesystem_space` (values, the `df -Pk` parser, `FilesystemSpaceProbe`) and
  `session_worktree_removal` (`SessionWorktreeRemoval`).
- `GetHostDisk` on a host service with no probe wired is `FAILED_PRECONDITION`; `tddy-daemon` wires
  `DfFilesystemSpaceProbe`.
- `tddy-session-split` takes `SessionWorktreeRemoval` by injection. `tddy-session-lifecycle` and
  `tddy-agent-launch` name `ShellSessionWorktreeRemoval` over their allowlisted edges (`P316`, `P37`).

## Decisions

Seven rows on the same target stand, because each needs a port cascade of its own:

| Row | Caller | What it still uses |
|---|---|---|
| `P37` | `tddy-agent-launch` | home-worktree creation, primary-checkout claims, the removal marker, the cut base, the pull-request port and target removal |
| `P120` | `tddy-daemon-livekit` | the git process runners, called from deep inside the session-room measurement, WIP-ref and diff paths and re-exported publicly |
| `P153` | `tddy-daemon-rpc` | git operations, session-target resolution, base freshness, sync state and the size calculator |
| `P256` | `tddy-session-activity` | pack execution, the removal marker and git-aware worktree removal, under session deletion and listing |
| `P278` | `tddy-session-files` | a listing port, which means a parameter-struct rewrite of the context-file and host-document readers and their callers |
| `P316` | `tddy-session-lifecycle` | loss and sync reads, the size calculator, session targets and git operations |
| `P370` | `tddy-tool-engine` | session targets and git operations |

Durable reference: [`worktree-service.md`](../../../packages/tddy-worktree-service/docs/worktree-service.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
