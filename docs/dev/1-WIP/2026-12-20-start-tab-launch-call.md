# Changeset: the call that starts an agent on a target is a recorded remote call (#start-tab 2/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four crates (tddy-remote-shell, tddy-service, tddy-agent-launch, tddy-tool-engine), a proto enum value, a spawned-process seam (the agent's PTY client against a stand-in target)
**Snapshot mode:** full — Rust and proto

## Initial Discovery

[2026-12-20-start-tab-launch-call-initial-discovery.md](./2026-12-20-start-tab-launch-call-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| `packages/tddy-agent-launch/docs/code-issues/oversized-file-remote-agent-launch.md` | ⚠ DURING | The file is 678 production lines. The settling logic goes in a new module `src/remote_agent_launch/launch_call.rs` (the record's own suggested seam family); `launch_on_target` gains at most two calls. Not fixed here. |
| `packages/tddy-agent-launch/docs/code-issues/complexity-remote-agent-launch-launch-on-target.md` | ⚠ DURING | `launch_on_target` keeps its 7 parameters; no new parameter (the record's fix is a parameter bundle — out of scope). |
| [`2026-11-23-split-remote-agent-launch-after-target-tmux.md`](../todo/2026-11-23-split-remote-agent-launch-after-target-tmux.md) | ⚠ DURING | Same constraint; the split stays deferred. |
| [`2026-11-28-agent-launch-tmux-tests-red-on-macOS.md`](../todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md) | ⚠ DURING | 5 tmux tests in `remote_agent_launch_acceptance.rs` are red on macOS. This node's tests launch **without** tmux (`remote.tmux = false`), so they run on macOS too; the tmux path settles through the same code. |

## Affected Packages

- **tddy-remote-shell**: [README.md](../../../packages/tddy-remote-shell/README.md) — `RecordedShell::interactive` records the call; `RemoteCallOutcome::Attached`.
- **tddy-service**: `proto/session.proto` — `StartRemoteCall.Outcome.OUTCOME_ATTACHED`; regenerated TS.
- **tddy-agent-launch**: `src/remote_agent_launch.rs`, new `src/remote_agent_launch/launch_call.rs`, `src/cli_session_worktree.rs` (`ProgressCalls`).
- **tddy-tool-engine**: `src/start_ledger/remote_calls.rs`, `src/start_ledger/progress_fold.rs` — `"attached"`.
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `session_pb.ts`.

## Related Feature Documentation

- [PRD-2026-12-20-start-launch-call.md](../../ft/daemon/1-WIP/PRD-2026-12-20-start-launch-call.md)
- [session-agent-roster.md](../../ft/daemon/session-agent-roster.md) § A start has a deadline

## Summary

`RecordedShell::interactive` tells its sink the interactive call started and returns the
`InteractiveCommand` with a settle handle; `launch_on_target` settles it after `judge_the_start` —
`Attached` when the agent started, `Exited{code}` when it died in its startup window, `Unreachable`
when the PTY spawn failed. The outcome reaches the stream, the ledger and the deadline error.

## Background

See the PRD: the interactive PTY call (`remote_agent_launch.rs:389-407`, from `shell.interactive` at
`:550`) is invisible to `RecordedShell`, so the slowest part of a many-call target start shows no
call in flight.

## Responsibility

- `tddy_remote_shell::RemoteCallOutcome::Attached`.
- `tddy_remote_shell::InteractiveCommand.call: Option<InteractiveCall>` and `InteractiveCall::settle(self, outcome)` (reports once; see Decisions for an unsettled call).
- `RecordedShell::interactive` reporting `started`.
- `tddy_agent_launch::remote_agent_launch::launch_call::{settle_launch_call}` and its use in `launch_on_target`.
- `StartRemoteCall.Outcome.OUTCOME_ATTACHED = 4` and its mapping in `ProgressCalls`.
- Ledger: `RemoteCallOutcome::Attached` (`"attached"`) in `tddy-tool-engine`.

## Boundaries

- Does not touch the one-call host-script launch, resume, terminal tabs or local launches.
- Does not split `remote_agent_launch.rs` or bundle `launch_on_target`'s parameters.
- Does not render the call in the web (the start log of n1 and the tab of n5 render any call).

## Placement

**Streak:** `#start-tab` — n2 of 8
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full
**Why standalone:** depends on no node of the streak, and no node depends on it — n1's log renders any outcome it is given.

## Dependencies

None.

## Draft PR contract

The first push publishes `RemoteCallOutcome::Attached`, `InteractiveCommand.call`,
`InteractiveCall::settle` (marked `// TODO(launch-call): implement`, reporting nothing),
`OUTCOME_ATTACHED` + regenerated TS, the ledger's `Attached` variant, an empty
`remote_agent_launch/launch_call.rs` exposing `settle_launch_call`, and the failing tests below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — standalone; its tests drive a stand-in target over the real `ssh` transport shim.
**Concurrent with:** n1 `task-log`
**Blocks:** nothing

## Scope

- [ ] The interactive call is reported started when asked for, with its scrubbed command
- [ ] `launch_on_target` settles it: attached / exited(code) / unreachable
- [ ] `ATTACHED` on the wire and in the ledger
- [ ] Docs at wrap (`session-agent-roster.md`, `project-concept.md` outcome list)

## Technical Changes

### State A

- `tddy-remote-shell/src/recorded.rs`: `RemoteCallOutcome { Exited{code}, TimedOut, Unreachable }` (:22-30); `RemoteCallSink { started, output, report }` (:60-75); `RecordedShell::exec`/`exec_observed` → `run` (records); `exec_streamed` (:140-142) and `interactive` (:144-146) pass through; call ids from a private `next_call_id`.
- `remote_agent_launch.rs::launch_on_target` (:363-426): recorded `exec`s, then `client_argv_and_env` → `transport_client_from` (:538) → `shell.interactive(command)` (:550); `spawn_rendered_client_main` (:389-407); `judge_the_start` (:602-650).
- `cli_session_worktree.rs:370-468` `ProgressCalls` maps the sink to `remote_call_activity` / `remote_call`.
- `tddy-tool-engine/src/start_ledger/remote_calls.rs`: `RemoteCallOutcome { Exited, TimedOut, Unreachable }`.

### State B

The interactive call is a recorded call: `started` when its argv is built, `report` with
`Attached`/`Exited`/`Unreachable` and its duration when `launch_on_target` settles it.

### Delta

#### tddy-remote-shell
- `RemoteCallOutcome::Attached`; `InteractiveCommand { …, call: Option<InteractiveCall> }` (`None` from every unrecorded shell); `pub struct InteractiveCall { id, address, command, started: Instant, sink }` with `pub fn settle(self, outcome: RemoteCallOutcome)`.
- `RecordedShell::interactive`: allocates an id, calls `sink.started`, returns the inner command with `call: Some(…)`.
#### tddy-service
- `session.proto` `StartRemoteCall.Outcome`: `OUTCOME_ATTACHED = 4` (check the enum's current max first).
#### tddy-agent-launch
- `src/remote_agent_launch/launch_call.rs`: `pub(crate) fn settle_launch_call(call: Option<InteractiveCall>, judged: &Result<RemoteLaunched, RemoteLaunchError>)`.
- `launch_on_target`: keep the `InteractiveCommand.call` from `client_argv_and_env` (it returns the client; carry the call out beside `argv`/`env`); on `spawn_rendered_client_main` error settle `Unreachable`; after `judge_the_start` call `settle_launch_call`.
- `cli_session_worktree.rs` `ProgressCalls::report`: map `Attached` → `OUTCOME_ATTACHED`.
#### tddy-tool-engine
- `start_ledger/remote_calls.rs`: `RemoteCallOutcome::Attached` (serde `attached`); `progress_fold.rs` maps it.

## Implementation — numbered green steps

1. **Outcome + handle in `tddy-remote-shell`.** Add `Attached`, `InteractiveCall`, `InteractiveCommand.call`; update every `InteractiveCommand { … }` literal (`grep -rn "InteractiveCommand {" packages/*/src`) with `call: None`. Implement `RecordedShell::interactive` and `InteractiveCall::settle` (report via the sink with the elapsed duration and an empty `stderr_tail`).
   Prove: `./dev cargo test -p tddy-remote-shell --test recorded_interactive`.
2. **Wire + ledger.** Add `OUTCOME_ATTACHED` to `session.proto`; regenerate TS
   (`./dev scripts/generated-code.sh write packages/tddy-client-web`, `… packages/tddy-rust-typescript-tests`);
   map it in `ProgressCalls`; add the ledger variant and fold mapping.
   Prove: `./dev cargo test -p tddy-tool-engine --test start_ledger_remote_calls` and `./dev bun run generated-code`.
3. **Settle in the launch.** Create `remote_agent_launch/launch_call.rs` (declare `mod launch_call;`
   in `remote_agent_launch.rs`); carry the call out of `client_argv_and_env`; settle on spawn
   failure and after `judge_the_start` (`Ok` → `Attached`; `Err` whose cause is the agent exiting in
   its startup window → `Exited{code}` with that code; any other `Err` → `Unreachable`).
   Prove: `./dev cargo test -p tddy-agent-launch --test launch_call_recording_acceptance`.
4. **Scoped gates.** `./dev cargo clippy -p tddy-remote-shell -p tddy-agent-launch -p tddy-tool-engine -- -D warnings`;
   `./dev cargo fmt --all --check`; `./dev cargo test -p tddy-remote-shell -p tddy-tool-engine`;
   `./dev cargo test -p tddy-agent-launch --test launch_call_recording_acceptance --test remote_agent_launch_acceptance`
   (5 tmux tests there are red on macOS before this change — compare against `master`, do not chase them);
   push; CI is the authority.
5. **Docs** at wrap: the PRD applied to `session-agent-roster.md` and `project-concept.md` (outcome list).

## Testing Plan

- **Acceptance** — `packages/tddy-agent-launch/tests/launch_call_recording_acceptance.rs`: a stand-in
  target over the `ssh` transport shim (the fixtures of `remote_agent_launch_acceptance.rs`:
  `a_target_that_runs_what_it_is_asked_to`, `an_agent_that_stays_up_on`,
  `an_agent_that_exits_at_once_on`, `an_unreachable_target` — moved to
  `tests/support/stand_in_target.rs` so both files share them, a mechanical move in its own commit),
  the remote shell wrapped in `RecordedShell::new(shell, capturing_sink)`, `remote.tmux = false`.
  The capturing sink records `started` and `report` in order.
- **Unit** — `packages/tddy-remote-shell/tests/recorded_interactive.rs` with the in-memory shell.
- **Ledger** — `packages/tddy-tool-engine/tests/start_ledger_remote_calls.rs` folds an
  `OUTCOME_ATTACHED` call.

## Acceptance Tests

### tddy-agent-launch — `tests/launch_call_recording_acceptance.rs`
- `the_launch_call_is_reported_started_before_the_agent_is_judged_started`
- `the_launch_call_names_the_target_and_the_remote_agent_command`
- `a_started_agent_settles_the_launch_call_attached_with_its_duration`
- `an_agent_that_exits_in_its_startup_window_settles_the_launch_call_exited_with_its_code`
- `no_credential_reaches_the_launch_calls_recorded_command`

### tddy-remote-shell — `tests/recorded_interactive.rs`
- `an_interactive_command_from_a_recorded_shell_reports_its_call_started`
- `settling_an_interactive_call_reports_it_once_with_its_outcome`
- `an_unrecorded_shells_interactive_command_carries_no_call`

### tddy-tool-engine — `tests/start_ledger_remote_calls.rs`
- `an_attached_launch_call_is_recorded_with_outcome_attached`
- `an_attached_call_leaves_the_in_flight_list`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-launch-call-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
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

## Technical Debt & Production Readiness

_(populated during development)_

## Decisions & Trade-offs

- **New outcome `attached`** (operator, 2026-12-20): the call does not end during the start; reporting
  it `Exited` would be false and leaving it in flight would make every succeeded start look stuck.
- **An unsettled `InteractiveCall` dropped without `settle`** reports nothing (no `Drop` side
  effect): every caller that asks a recorded shell for an interactive command and spawns it must
  settle it. Only `launch_on_target` does today; other `interactive` callers (terminal tabs, resume)
  get `call: Some` from a recorded shell only if they are handed one — they are not, today.
- **Unreachable for a failed PTY spawn**: nothing ran on the target.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
