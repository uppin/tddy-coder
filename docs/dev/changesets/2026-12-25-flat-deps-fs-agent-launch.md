# 2026-12-25 — Agent launch, coder, tools and session-split take the filesystem port from their caller

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/fs-agent-launch` (stack `fs-contract`, 10 of 10)
**PR:** `#1385` (`#flat-deps` 15/15)
**Snapshot mode:** full

## Summary

Cuts four deep → deep edges to `tddy-fs` without changing behaviour. `tddy-agent-launch`, `tddy-coder`,
`tddy-session-split` and `tddy-tools` depend on `tddy-fs-contract` (their tests on `tddy-fs-testing`) and build no
filesystem: the caller passes the port. The port is described in
[`filesystem-port.md`](../../../packages/tddy-fs/docs/filesystem-port.md).

## Technical changes

- **The `DiskFs` convenience forms are deleted** and the `_on` forms stay (`start_workspace_session_on`,
  `start_agent_clone_session_on`, `plan_host_pty_on`, `sandboxed_start_route_on`, `persisted_at_on`, ...). Functions
  that had no `_on` form take an `fs` parameter, after `git` where they take one.
- **Long-lived values hold `Arc<dyn Fs>`** from their constructor. `HostSessionSockets::new(framing, fs)` and
  `PermissionServer::new(fs)` take it, and neither has a `Default` any more.
- **Arguments grouped into structs** where the added port took a function past seven (`StandingRole`, `RecordedMain`,
  `SemanticIndexStart`, `CloneRequester`, `ResumedSession`, `CloneStep`, `Turn`, `BackendPorts`, `InitialChangeset`,
  `CodebasePairing`, `WorktreePorts`, `RunPorts`), so no `#[allow(clippy::too_many_arguments)]` is added.
- **Child modules** took one block each out of files the port would have grown past their budget, moved as they were:
  `remote_cli/connect_json.rs` and `server/status_report.rs` (`tddy-tools`), `run/web_serving.rs` (`tddy-coder`),
  `service_util/initial_changeset.rs` (`tddy-session-split`), and in `tddy-agent-launch`
  `cli_session_pointer/remote_owner.rs`, `cli_session_worktree/recorded_shell.rs`,
  `opencode_cli_spawn/harness_launch/tmux_pane.rs`, `opencode_cli_spawn/resume/reporting.rs`,
  `session_acting_identity/local_gh.rs`, `svc_signal_delete_session/target_records.rs`,
  `svc_start_sandboxed_cli_harness_session/jail_hooks.rs` and `terminate_task/kill.rs`.
- **Rows deleted:** `P418`, `P442`, `P533`, `P564`, from `tools/flat-dependencies/allowlist.json` and `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 491 | 487 |
| `T` rows | 53 | 53 |
| Deep fan-in of `tddy-fs` | 11 | 7 |

## Code issues and backlog

- Closed: `tddy-tools` `oversized-file-remote-cli` (`remote_cli.rs` 509 → 407 production lines), with the record
  deleted.
- The other touched `oversized-file` records stay, each with a new measurement row; three files over the budget
  gained a record.
- Files already over the budget that grew by five lines or fewer:
  [todo](../todo/2026-12-26-fs-port-threading-agent-launch-oversized-files.md).

## Left open

- `tddy-fs` rows that remain: `P461` (`tddy-daemon-rpc`), `P527` (`tddy-session-lifecycle`) and `P556`
  (`tddy-telegram-control`) are libraries that still build a filesystem at their own call sites, cut by a later
  change; `P477` (`tddy-index-daemon`), `P500` (`tddy-sandbox-qemu`), `P505` (`tddy-sandbox-runner`) and `P552`
  (`tddy-supervisor`) are programs that build their own filesystem.
- `tddy-agent-launch` is over 10,000 lines; the split stays with
  [`flat-dependencies-split-order`](../todo/2026-12-25-flat-dependencies-split-order.md).
