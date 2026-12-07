# Changeset: a session's agent run is recorded, so an ended or closed session is never re-attached

**Date**: 2026-12-07
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — four crates (changeset, cli-sessions, session-lifecycle, daemon), shutdown-vs-end ordering semantics, an on-disk per-session record
**Base**: `master` (stack root)
**PR**: [#1180](https://github.com/uppin/tddy-coder/pull/1180)

## Initial Discovery

[2026-12-07-agent-run-record-initial-discovery.md](./2026-12-07-agent-run-record-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md](../todo/2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md) | **During.** This node fixes the durable end, the re-attach skip and "a close never holds" (fixes 1, 2 and 4 of the four in the entry). Fix 3 (unreachable is not live) belongs to `#live-truth` 3/5, which claims the entry. Here it is a reference only. |
| [2026-11-24-session-stop-time-not-recorded.md](../todo/2026-11-24-session-stop-time-not-recorded.md) | ✅ **RESOLVED HERE.** A confirmed end stamps `.session.yaml` `updated_at`. |
| `packages/tddy-cli-sessions/docs/code-issues/oversized-file-tmux-reattach.md` (534 lines, unclaimed) | **During.** This node grows `tmux_reattach.rs` (end cause, stop-without-hold), so its `/pr-wrap` 3.5 splits the file. `#live-truth` 3/5 grows it too, so the split here also lands under that node. |

## Affected Packages

- `tddy-changeset`: new `agent_run_record` module.
- `tddy-cli-sessions`: `AgentStart` broadcast, `AgentEnd` cause, stop without hold.
- `tddy-session-lifecycle`: the run-record forwarder, the re-attach skip, and the close's stop.
- `tddy-agent-launch`: the lazy re-attach skip (`claude_cli_tmux.rs`).
- `tddy-daemon`: wiring (`runtime/mount_host.rs`).

## Related Feature Documentation

- [PRD-2026-12-07-agent-run-record.md](../../ft/daemon/1-WIP/PRD-2026-12-07-agent-run-record.md)
- [session-liveness.md](../../ft/daemon/session-liveness.md)

## Summary

A session's directory records its agent's run in the file `agent-run`: `running <time>`, or `ended <time> <outcome>`.

- **When it is written:** the daemon writes it from the CLI manager's start and end announcements. An end caused by the daemon's own shutdown leaves the record `running`.
- **What reads it:** the startup and lazy re-attach skip a session recorded ended, or carrying `worktree-removed`.
- **The close:** it stops a session's client without handing it to a detach watcher.

## Responsibility

- **`tddy-changeset::agent_run_record`.** It owns:
  - `AgentRun` (`Running { since }`, `Ended { at, outcome }`);
  - `record_agent_running_on(fs, session_dir)`;
  - `record_agent_ended_on(fs, session_dir, outcome)`, which also stamps `updated_at` in `.session.yaml` when the record was `running`;
  - `agent_run_on(fs, session_dir) -> Option<AgentRun>` (`None` for a session with no record);
  - the `AGENT_RUN_RECORD` file name.
- **`tddy-cli-sessions`.** It owns:
  - `AgentStart { session_id, os_user }` and `CliSessionManager::agent_starts()`, announced when a **main** terminal registers (spawn, resume or re-attach);
  - `AgentEnd.cause: AgentEndCause` (`Exited`, `Stopped`, `Shutdown`), where `kill_all` marks the ends it causes `Shutdown`;
  - `CliSessionManager::stop_session_unheld(session_id)`, which stops the session's terminals and its detach watchers, and never hands a cancelled client to a watcher.
- **`tddy-session-lifecycle`.** It owns:
  - `agent_run_records::record_agent_runs(starts, ends, sessions_base_resolver)`, the forwarder;
  - `ReattachSkip::AgentEnded` and `ReattachSkip::Closed`, checked in `reattach_live_tmux_tabs`;
  - the close's switch to `stop_session_unheld`.
- **`tddy-agent-launch`.** The lazy `reattach_when_recorded` returns the same two skips.
- **`tddy-daemon`.** It starts the forwarder next to `forward_agent_ends`.

## Boundaries

This node does **not**:
- change `is_active`, the live set, the watcher's probing, or add `SessionEntry.liveness` (`#live-truth` 3/5);
- change `.session.yaml` `status`, or add any yaml field;
- record runs of **sandboxed** or **`tool`** sessions. Their holders are not the CLI manager, and their liveness is outside the Coder incident. A future-enhancement todo is written at wrap if it is still wanted;
- touch the web, or any proto.

## Placement

**Streak:** `#live-truth`, n1 of 5.
**Unit:** stack `agent-run-record`, position 1 of 5 (**n1** · n2 · n3 · n4 · n5).
**Base:** `master`.
**Why stacked:** n3 derives `WAS_LIVE` from this node's record, and reads its behaviour. n4 and n5 sit above n3.

## Dependencies

None. This node is the stack root.

## Draft PR contract

The first push is the owned surface, compiling with `// TODO(agent-run-record): implement` bodies, plus the failing tests below:
- `agent_run_record` with its four functions and `AgentRun`;
- `AgentStart`, `agent_starts()`, `AgentEndCause` and `AgentEnd.cause`;
- `stop_session_unheld`;
- the forwarder signature;
- the two `ReattachSkip` variants with their Display reasons.

## Green wave

**Wave:** 1 of 3.
**Greenable independently:** yes. Every test drives this node's own record, announcements and re-attach skip, over fake tmux locations and an in-memory filesystem or tempdir.
**Concurrent with:** n2 (PR number in its own changeset).
**Blocks:** n3, whose `WAS_LIVE` test needs a running record written by this node's forwarder.

Edges (`⇒` = behaviour need): `n1 ⇒ n3`, `n3 → n4`, `n2 ⇒ n5`, `n4 ⇒ n5`.

## Scope

- [ ] The run record module and its tests.
- [ ] Start announcement and end cause in the CLI manager. A shutdown is not an end.
- [ ] The forwarder writes `running` and `ended`, and stamps `updated_at` on an end.
- [ ] Startup and lazy re-attach skip ended and closed sessions. A session with no record is unchanged.
- [ ] A close never hands its cancelled client to a detach watcher.
- [ ] The daemon wires the forwarder.

## Technical Changes

### State A

- `AgentEnd` is a broadcast only (`cli_session_manager/agent_end.rs`). `kill_all` (`terminals.rs:251`) cancels every main, and a PTY main then announces `AgentEnd` with outcome "stopped by the daemon" (`pty_spawn.rs:310-353`).
- The re-attach has no record to read.
  - Startup: `svc_reattach_live_tmux_tabs.rs:60,98-132`.
  - Lazy: `claude_cli_tmux.rs:79-143`.
- The close's `stop_what_holds_the_worktree` (`close_tabs.rs:122-139`) calls `stop_session`, whose cancelled tmux client is classified (`tmux_reattach.rs:392-414`) and held (`pty_spawn.rs:343`) when its target cannot be asked.

### State B

A session directory carries `agent-run`.
- `running` is written on every main registration. `ended` is written on every end except one caused by shutdown.
- A restart reads it, and never probes or holds an ended or closed session.
- A close stops without holding.

### Delta

- **`tddy-changeset`:** new `src/agent_run_record.rs`, exported from `lib.rs`.
- **`tddy-cli-sessions`:**
  - `agent_end.rs`: `AgentStart`, `AgentEndCause`, the start channel.
  - `terminals.rs`: `kill_all` sets the shutdown cause before cancelling, and `stop_session_unheld`.
  - `pty_spawn.rs`: announces a main's start, and skips the hold for an unheld stop.
- **`tddy-session-lifecycle`:**
  - new `agent_run_records.rs`;
  - the startup skip in `svc_reattach_live_tmux_tabs.rs`;
  - `reattach_outcome.rs` variants;
  - `close_tabs.rs` uses `stop_session_unheld`.
- **`tddy-agent-launch`:** the lazy skip in `claude_cli_tmux.rs`.
- **`tddy-daemon`:** `mount_host.rs` starts the forwarder.

## Implementation Milestones

- [ ] `agent_run_record` round-trips: running, then ended. `updated_at` is stamped only from running.
- [ ] `kill_all`'s ends carry `Shutdown`, a user stop's carry `Stopped`, and a process exit's carry `Exited`.
- [ ] The forwarder keeps `running` on `Shutdown`.
- [ ] Startup skip: ended → `AgentEnded`, marker → `Closed`, none → probed.
- [ ] The lazy skip has the same three outcomes.
- [ ] A close of an unreachable target leaves `watched_sessions()` without the session.

## Testing Plan

Integration tests in each crate's `tests/`, over the existing fakes: `FakeTmuxLocation`, the stand-in target of `remote_target_tmux_reconnect`, and tempdir session directories. Unit tests sit in `agent_run_record.rs`. Nothing needs a real Coder host or LiveKit.

## Acceptance Tests

| Test | File |
|---|---|
| `a_started_session_records_its_agent_running` | `packages/tddy-session-lifecycle/tests/agent_run_record_acceptance.rs` |
| `an_exited_agent_records_ended_with_its_outcome_and_stamps_updated_at` | same |
| `a_daemon_shutdown_leaves_running_sessions_recorded_running` | same |
| `a_restart_does_not_probe_a_target_session_recorded_ended` | `packages/tddy-session-lifecycle/tests/remote_target_tmux_reconnect/mod.rs` |
| `a_restart_does_not_probe_a_closed_session` | same |
| `a_session_without_a_run_record_reattaches_as_before` | same |
| `a_close_against_an_unreachable_target_leaves_no_watcher_holding_it` | `packages/tddy-session-lifecycle/tests/close_target_session.rs` |

Unit and integration tests:

| Test | File |
|---|---|
| `running_then_ended_round_trips`, `ended_from_running_stamps_updated_at`, `ended_without_running_does_not_stamp`, `no_record_reads_none` | `packages/tddy-changeset/src/agent_run_record.rs` |
| `kill_all_marks_its_ends_shutdown`, `stop_session_marks_its_end_stopped`, `a_main_registration_announces_a_start` | `packages/tddy-cli-sessions/tests/agent_end.rs` |
| `stop_session_unheld_starts_no_watcher_when_the_probe_errors` | `packages/tddy-cli-sessions/tests/tmux_reattach.rs` |
| `the_lazy_reattach_skips_an_ended_session` | `packages/tddy-session-lifecycle/tests/claude_cli_tmux_reattach_acceptance.rs` |

## Technical Debt & Production Readiness

- **Pre-existing on master:** `cargo clippy -D warnings` on any crate depending on `tddy-session-activity` stops at `packages/tddy-session-activity/src/session_deletion.rs:10` (`use tddy_fs::Fs as _;` is unused). The contract commit was linted on `tddy-changeset` only (clean). Builds of all four crates' tests pass.
- **Scoped test runs need** `./dev cargo build -p tddy-tools-cli -p tddy-sandbox-runner -p tddy-sandbox-darwin --bins` first. Without it the target suites fail with "tddy-tools is unavailable", which is not this node's red.

## Red state (contract commit)

| Test | Fails with |
|---|---|
| `agent_run_record::tests::{a_running_agent_reads_back_running, an_ended_agent_reads_back_ended_with_its_outcome, an_end_after_a_running_record_stamps_updated_at, a_resume_after_an_end_reads_back_running_again}` | the record reads `None` (2 guards pass) |
| `agent_end::{a_main_registration_announces_its_agent_start, a_main_cancelled_by_the_daemons_shutdown_…, a_main_stopped_by_the_daemon_announces_its_end_as_stopped}` | no start is announced; cause `Exited` instead of `Shutdown` or `Stopped` |
| `tmux_reattach::a_stop_without_hold_releases_a_session_a_watcher_holds_while_its_target_cannot_be_asked` | "a watcher still holds the session" (the hold is proven first) |
| `agent_run_record_acceptance::*` (3) | "the record reads None" |
| `tmux_reconnect::daemon_start_does_not_probe_a_{target_session_recorded_ended,closed_target_session}` | left with "its target could not be reached" |
| `tmux_reconnect::daemon_start_reattaches_a_target_session_recorded_running` | passes (guard: `running` never skips) |
| `close_target_session::a_close_releases_a_session_a_watcher_holds_while_its_target_tmux_cannot_be_asked` | "a watcher still holds the session" after 20 s |
| `claude_cli_tmux_reattach_acceptance::the_first_stream_does_not_reattach_a_session_whose_agent_is_recorded_ended` | `Reattached`, not `Skipped(AgentEnded)` |


## Decisions & Trade-offs

- **A file, not a yaml field.** `SessionMetadata` is `deny_unknown_fields`, so an older daemon must still read the record. This mirrors `worktree-removed`.
- **Shutdown is a cause, not a missing end.** `kill_all` marks its ends rather than suppressing them, so the bus still announces the stop and only the record ignores it.
- **No record means today's behaviour.** The first start after the upgrade must not skip a tmux agent that outlived the old daemon. Reading "no record" as ended would do exactly that.
- **Written from announcements, not from each start path.** There are many start and resume paths (claude-cli, cursor, target, tmux, PTY), but only one place registers a main terminal.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-07-agent-run-record-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
