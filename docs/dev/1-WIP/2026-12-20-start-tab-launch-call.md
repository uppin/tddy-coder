# Changeset: the call that starts an agent on a target is a recorded remote call (#start-tab 2/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress — contract pushed (surface + failing tests)
**PR**: [#1272](https://github.com/uppin/tddy-coder/pull/1272)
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

- **tddy-remote-shell**: [README.md](../../../packages/tddy-remote-shell/README.md) — `RemoteShell::interactive_call` / `RecordedShell` record the call; `RemoteCallOutcome::Attached`.
- **tddy-service**: `proto/session.proto` — `StartRemoteCall.Outcome.OUTCOME_ATTACHED`; regenerated TS.
- **tddy-agent-launch**: `src/remote_agent_launch.rs`, new `src/remote_agent_launch/launch_call.rs`, `src/cli_session_worktree.rs` (`ProgressCalls`).
- **tddy-tool-engine**: `src/start_ledger/remote_calls.rs`, `src/start_ledger/progress_fold.rs` — `"attached"`.
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `session_pb.ts`.

## Related Feature Documentation

- [PRD-2026-12-20-start-launch-call.md](../../ft/daemon/1-WIP/PRD-2026-12-20-start-launch-call.md)
- [session-agent-roster.md](../../ft/daemon/session-agent-roster.md) § A start has a deadline

## Summary

`RecordedShell::interactive_call` tells its sink the interactive call started and returns the
`InteractiveCommand` with a settle handle (`InteractiveCall`); `launch_on_target` settles it after `judge_the_start` —
`Attached` when the agent started, `Exited{code}` when it died in its startup window, `Unreachable`
when the PTY spawn failed. The outcome reaches the stream, the ledger and the deadline error.

## Background

See the PRD: the interactive PTY call (`remote_agent_launch.rs:389-407`, from `shell.interactive` at
`:550`) is invisible to `RecordedShell`, so the slowest part of a many-call target start shows no
call in flight.

## Responsibility

- `tddy_remote_shell::RemoteCallOutcome::Attached`.
- `RemoteShell::interactive_call(&self, command) -> (InteractiveCommand, Option<InteractiveCall>)` (default: `(self.interactive(command), None)`) and `InteractiveCall::settle(self, outcome)` (reports once; see Decisions for an unsettled call).
- `RecordedShell::interactive_call` reporting `started`; `PinnedAgentShell::interactive_call` forwarding to its inner shell.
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

The first push publishes `RemoteCallOutcome::Attached`, `RemoteShell::interactive_call`,
`InteractiveCall::settle` (marked `// TODO(launch-call): implement`, reporting nothing),
`OUTCOME_ATTACHED` + regenerated TS, the ledger's `Attached` variant, an empty
`remote_agent_launch/launch_call.rs` exposing `settle_launch_call`, and the failing tests below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — standalone; its tests drive a stand-in target over the real `ssh` transport shim.
**Concurrent with:** n1 `task-log` (#1268)
**Blocks:** nothing

## Scope

- [ ] The interactive call is reported started when asked for, with its scrubbed command
- [ ] `launch_on_target` settles it: attached / exited(code) / unreachable
- [ ] `ATTACHED` on the wire and in the ledger
- [ ] No recorded command carries a secret variable's value (session token, API key) — the name stays, the value is masked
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
- `RemoteCallOutcome::Attached`; `pub struct InteractiveCall { id, address, command, started: Instant, sink }` with `pub fn id(&self)` and `pub fn settle(self, outcome: RemoteCallOutcome)`.
- `RemoteShell::interactive_call` — a provided trait method returning `(self.interactive(command), None)`. Chosen in pass 2 over the planned `InteractiveCommand.call` field: the field would touch 33 `InteractiveCommand { … }` literals and cost the type its `PartialEq`/`Eq`/`Default` derives (a sink is not comparable).
- `RecordedShell::interactive_call`: allocates an id, calls `sink.started` with the scrubbed command head, returns the inner command and `Some(call)`.
- `PinnedAgentShell::interactive_call`: forwards to `inner.interactive_call` with the pinned command, so a recorded shell inside it still records (a `TODO(launch-call)` marks it).
#### tddy-service
- `session.proto` `StartRemoteCall.Outcome`: `OUTCOME_ATTACHED = 4` (check the enum's current max first).
#### tddy-agent-launch
- `src/remote_agent_launch/launch_call.rs`: `pub(crate) enum LaunchJudged { Started, ExitedDuringStartup { status }, NeverStarted }` and `pub(crate) fn settle_launch_call(call: Option<InteractiveCall>, judged: LaunchJudged)`; the module is `#[allow(dead_code)]` until step 3 wires it (remove the allow then).
- `launch_on_target`: `transport_client_from` calls `shell.interactive_call` and carries the call out beside `argv`/`env`; on `spawn_rendered_client_main` error settle `Unreachable`; after `judge_the_start` call `settle_launch_call`.
- `cli_session_worktree.rs` `ProgressCalls::report`: map `Attached` → `OUTCOME_ATTACHED`.
#### tddy-tool-engine
- `start_ledger/remote_calls.rs`: `RemoteCallOutcome::Attached` (serde `attached`); `progress_fold.rs` maps it.

## Implementation — numbered green steps

1. **Handle in `tddy-remote-shell`** (`src/recorded.rs`, `src/pinned_agent.rs`). Implement `RecordedShell::interactive_call` (id from `next_call_id`, `sink.started` with `command_head(command)`, `Some(InteractiveCall { … started: Instant::now() })`), `InteractiveCall::settle` (one `sink.report` with the elapsed duration and an empty `stderr_tail`), and `PinnedAgentShell::interactive_call` forwarding with the pinned command.
   Prove: `./dev cargo test -p tddy-remote-shell --test recorded_shell`.
1b. **Secret variables in recorded commands** (`tddy-remote-shell/src/redact.rs`). Extend
   `scrub_credentials` so an assignment `NAME=value` whose name contains `TOKEN`, `SECRET`,
   `PASSWORD` or `PASSPHRASE`, or ends in `KEY`, keeps its name and has its value replaced by `***`,
   in each form a command carries it: bare (`NAME=v`), single- or double-quoted, and inside a login
   shell's `-lc '…'` as `NAME='\''v'\''`. Every recorded call goes through `command_head`, so this
   covers `exec`, streamed and interactive calls alike. Add a unit test per form beside the existing
   ones in `redact.rs`.
   Prove: `./dev cargo test -p tddy-remote-shell --test recorded_shell secret`.
2. **Wire + ledger.** Add `OUTCOME_ATTACHED` to `session.proto`; regenerate TS
   (`./dev scripts/generated-code.sh write packages/tddy-client-web`, `… packages/tddy-rust-typescript-tests`);
   (both done in the contract commit, as is the `ProgressCalls` mapping and the ledger variant); fold
   `OUTCOME_ATTACHED` → `RemoteCallOutcome::Attached` in `start_ledger/remote_calls.rs::remote_call_record` (the `TODO(launch-call)`).
   Prove: `./dev cargo test -p tddy-tool-engine --test start_ledger`.
3. **Settle in the launch.** Create `remote_agent_launch/launch_call.rs` (declare `mod launch_call;`
   in `remote_agent_launch.rs` — both exist in the contract); carry the call out of
   `client_argv_and_env` / `transport_client_from`; settle on spawn failure (`Unreachable`) and after
   `judge_the_start` via `settle_launch_call` (`Ok` → `Attached`; `ExitedDuringStartup` →
   `Exited{code}` with that status; `AgentNeverStarted`/`AgentNeverAnswered` → `Unreachable`).
   Prove: `./dev cargo test -p tddy-agent-launch --test remote_agent_launch_acceptance`.
4. **Scoped gates.** `./dev cargo clippy -p tddy-remote-shell -p tddy-agent-launch -p tddy-tool-engine -- -D warnings`;
   `./dev cargo fmt --all --check`; `./dev cargo test -p tddy-remote-shell -p tddy-tool-engine`;
   `./dev cargo test -p tddy-agent-launch --test remote_agent_launch_acceptance` (19 existing tests
   green on this Mac at the contract commit, tmux ones included);
   push; CI is the authority.
5. **Docs** at wrap: the PRD applied to `session-agent-roster.md` and `project-concept.md` (outcome list).

## Testing Plan

- **Acceptance** — appended to `packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs`
  (pass 2 kept them beside the stand-in target fixtures rather than moving those to a support
  module): `ADaemon::launches_recorded[_with]` wraps the target's `SshShell` in
  `RecordedShell::new(shell, ACallLog)`, `remote.tmux = false`; `ACallLog` keeps `started` and
  `report` events in order.
- **Unit** — appended to `packages/tddy-remote-shell/tests/recorded_shell.rs` with the in-memory shell.
- **Ledger** — appended to `packages/tddy-tool-engine/tests/start_ledger.rs`: folds an
  `OUTCOME_ATTACHED` call.

## Acceptance Tests

### tddy-agent-launch — `tests/remote_agent_launch_acceptance.rs`
- `the_launch_call_is_reported_started_before_the_agent_is_judged_started`
- `the_launch_call_names_the_target_and_the_remote_agent_command`
- `a_started_agent_settles_the_launch_call_attached_with_its_duration`
- `an_agent_that_exits_in_its_startup_window_settles_the_launch_call_exited_with_its_code`
- `no_session_token_survives_in_the_launch_command_as_the_recorder_keeps_it` — asserts on the whole
  launch command as scrubbed, before truncation: the launch env starts ≥ 216 characters in for any
  worktree path, so a test on the 200-character head alone could never see a leak there

### tddy-session-lifecycle — `tests/host_launch_one_call_start_acceptance.rs`
- `a_one_call_starts_launch_call_is_told_started_and_ended_with_the_scripts_exit` — since #1270 a
  host with an installed script starts through one `exec` of `~/.tddy/bin/tddy-start-session`
  (manifest on stdin), which `RecordedShell::exec` already records; the call ends when the script
  returns, so it is `Exited` 0, not `Attached`

### tddy-remote-shell — `tests/recorded_shell.rs`
- `an_interactive_call_from_a_recorded_shell_is_told_as_started_with_its_command`
- `settling_an_interactive_call_reports_it_once_under_its_id_with_its_outcome`
- `an_interactive_calls_recorded_command_never_carries_a_credential`
- `an_interactive_calls_recorded_command_names_a_secret_variable_but_never_its_value`
- `a_reported_call_never_carries_a_secret_variables_value` (an `exec`: red today — the token is recorded verbatim)
- `an_unrecorded_shells_interactive_call_carries_no_call_to_settle` (guard — passes by design)

### tddy-tool-engine — `tests/start_ledger.rs`
- `an_attached_launch_call_is_recorded_with_outcome_attached_and_no_exit_code` (also asserts the
  call has left the in-flight list)

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-launch-call-initial-discovery.md`)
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

## Technical Debt & Production Readiness

### Red state at the contract commit (2026-12-20)

- ❌ 11 new tests failing for this node's missing implementation: 5 in
  `remote_agent_launch_acceptance.rs` (4: no launch call is told — `one launch call was told: []`;
  `no_session_token_…`: the scrubbed whole command still carries the token), 5 in
  `recorded_shell.rs` (3: `RecordedShell::interactive_call` passes through; 2: a secret variable's
  value is recorded verbatim — a leak in today's code for any call), 1 in `start_ledger.rs`
  (`OUTCOME_ATTACHED` still folds to `Exited`).
- ✅ Guard passing by design: `an_unrecorded_shells_interactive_call_carries_no_call_to_settle`.
- ✅ Existing suites green on the surface: `recorded_shell` 6/6, `start_ledger` 19/19,
  `remote_agent_launch_acceptance` 19/19.
- Scoped packages verified: `tddy-remote-shell`, `tddy-tool-engine`, `tddy-agent-launch`,
  `tddy-session-lifecycle` (one test file).
- ✅ Guard: `a_one_call_starts_launch_call_is_told_started_and_ended_with_the_scripts_exit`
  (`tddy-session-lifecycle`) passes at the contract commit — #1270's one-call path is already a
  recorded call through `RecordedShell::exec` (told started, ended `Exited` 0). It pins that
  behaviour; `host_launch_one_call_start_acceptance` 2/2.
- 🔒 Out of scope, recorded for the operator: on the legacy (many-call) path the session token travels
  in the remote command's argv (`env -i … TDDY_REMOTE_SESSION_TOKEN='…'`), so it is visible in `ps`
  on the target. This node only keeps it out of what is recorded.
- ⚠️ Pre-existing, not this node's: `cargo clippy … -- -D warnings` stops in `tddy-session-activity`
  (`src/session_deletion.rs:10`, unused import `tddy_fs::Fs`), on master too. Without `-D`, clippy
  reports nothing in this node's three crates.
- 🔗 Integration with n1 (#1268, merged independently): n1's start-log renderer writes the call's
  `outcome` attribute from the proto enum; whichever of n1/n2 merges second makes `OUTCOME_ATTACHED`
  render as `attached` with the ✓ text ("✓ host: cmd (… s)"), per the PRD.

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
