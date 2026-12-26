# 2026-12-25 — Session-activity, daemon-sandbox, daemon-livekit and five more take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-session-activity` (stack `fs-contract`, 9 of 10)
**PR:** `#1384` (`#flat-deps` 14/15)
**Snapshot mode:** full

## Summary

Cuts seven deep → deep edges to `tddy-fs` without changing behaviour. `tddy-sandbox-darwin`, `tddy-session-agents`,
`tddy-daemon-sandbox`, `tddy-session-activity`, `tddy-cli-sessions`, `tddy-daemon-livekit` and `tddy-host-roster`
depend on `tddy-fs-contract` (their tests on `tddy-fs-testing`) and build no filesystem: the caller passes the port.
`tddy-sandbox-qemu`'s library takes the port as well, but the crate keeps `tddy-fs` for its own binary. The port is
described in [`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted** and the `_on` forms stay (`open_on`, `list_sessions_in_dir_on`,
  `delete_session_directory_on`, `record_answer_wait_on`, ...). Functions that had no `_on` form take an `fs`
  parameter.
- **Long-lived values hold `Arc<dyn Fs>`** from their constructor. `HostRosterDeps` and `AgentTmuxStart` carry it as
  a field.
- **`start_agent_tmux_session` / `start_agent_tmux_session_via_shell`** take the `AgentTmuxStart` itself.
- **`tddy-host-roster`** looks sessions up through the port only: the sessions-dir listing and the session-dir checks
  of `SessionDirRosterSource`, `ConfiguredSessionOwners` and `HostRoster` included, each with a `MemFs` behaviour
  test. The port's `read_dir` answers entries sorted, so the hosts of child sessions appear in session-directory
  name order; a failed entry read fails the listing.
- **New module** `tddy-agent-launch/src/session_entry_wire.rs`, and `canonical_on` / `canonical_exec` in
  `tddy-daemon-sandbox/src/runner_paths.rs`, so that two files over the length budget do not grow.
- **Rows deleted:** `P433`, `P458`, `P465`, `P473`, `P498`, `P516`, `P518`, from
  `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.
- **Row kept:** `P500` (`tddy-sandbox-qemu` → `tddy-fs`): the crate is its own program, and the edge is for the
  change that splits programs into whole parts.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 537 | 530 |
| `T` rows | 68 | 68 |
| Deep fan-in of `tddy-fs` | 19 | 12 |

| File (production lines) | Before | After |
| --- | --- | --- |
| `tddy-agent-launch/src/session_coordinate_handlers.rs` | 533 | 515 |
| `tddy-daemon-sandbox/src/workspace_tool_sandbox.rs` | 745 | 739 |
| `tddy-session-agents/src/session_agent_clone.rs` | 1164 | 1164 |

## Code issues and backlog

- No code issue is closed: the touched `oversized-file` records stay, each with a new measurement row.
- Files already over the budget that grew by five lines or fewer:
  [todo](../todo/2026-12-26-fs-port-threading-session-activity-oversized-files.md).

## Left open

- `tddy-session-activity` is over 10,000 lines; the split stays with
  [`flat-dependencies-split-order`](../todo/2026-12-25-flat-dependencies-split-order.md).
- Callers in crates that still depend on `tddy-fs` pass `DiskFs`.
