# Changeset: an unreachable session lists as UNREACHABLE, never live

**Date**: 2026-12-07
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 5. It reaches several row-4 signals at once:
- a proto contract (`SessionLiveness`);
- detach-watcher state semantics across concurrent probes;
- several crates (cli-sessions, session-activity, agent-launch, service);
- a superseded shipped decision (the `#target-reconnect` hold).

**Base**: `feature/live-truth/resume-progress` (n2, #1181)
**PR**: [#1182](https://github.com/uppin/tddy-coder/pull/1182)

## Initial Discovery

[2026-12-07-liveness-states-initial-discovery.md](./2026-12-07-liveness-states-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| [2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md](../todo/2026-12-07-unreachable-coder-sessions-listed-active-after-restart.md) | ✅ **RESOLVED HERE.** This node claims the entry. Fix 3 (unreachable is not live) is done here; fixes 1, 2 and 4 landed in n1 (`#live-truth` 1/5), below this node. |
| `packages/tddy-cli-sessions/docs/code-issues/oversized-file-tmux-reattach.md` | **Closed by n1** — its wrap split the file and deleted the record. This node's watcher-state change keeps the part holding `DetachWatch` under the budget (490 production lines). |

## Affected Packages

- `tddy-cli-sessions`: the watcher's held-alive and unreachable sets, `unreachable_agent_sessions`.
- `tddy-daemon-kernel`: `LiveSessions` gains the unreachable set and `may_be_running`.
- `tddy-agent-launch`: the live-set assembly (`svc_signal_session.rs:136-142`), and branch ownership.
- `tddy-session-activity`: `session_reader` derives `liveness`.
- `tddy-service`: `SessionLiveness`, `SessionEntry.liveness = 46`.

## Related Feature Documentation

- [PRD-2026-12-07-liveness-states.md](../../ft/daemon/1-WIP/PRD-2026-12-07-liveness-states.md)
- [session-liveness.md](../../ft/daemon/session-liveness.md) (§ The rule is superseded)

## Summary

A detach watcher whose last probe could not be asked holds its session **unreachable**, not live. The listing reports:
- `LIVE` (held: a terminal, a sandbox, a tab jail, a process tab, or a held-alive watcher);
- `UNREACHABLE` (an unreachable watcher);
- `WAS_LIVE` (n1's record says `running`, and nothing holds the session);
- `STOPPED` (anything else).

`is_active` is true for `LIVE` only. Branch ownership and the project soft-delete refusal treat `UNREACHABLE` as possibly running.

## Responsibility

- **`tddy-cli-sessions`.**
  - `DetachWatchers` keeps `held` (alive) and `unreachable` sets.
  - `watch_detached` and an errored-probe `hold_detached_agent` start in `unreachable`.
  - `Ok(true)` moves the session to `held`, and `Err` to `unreachable`.
  - The grace-release is removed.
  - It owns `CliSessionManager::unreachable_agent_sessions()`.
- **`tddy-daemon-kernel`.** It owns `LiveSessions::unreachable()` and `LiveSessions::may_be_running(id)`.
- **`tddy-agent-launch`.** It assembles the unreachable set beside the live one. Branch ownership (`session-branch-conflict`) and the project soft-delete refusal use `may_be_running`.
- **`tddy-session-activity`.** `SessionEntry` (the Rust struct) gains `liveness`, which `list_sessions_in_dir_on` derives.
- **Proto.** `enum SessionLiveness { SESSION_LIVENESS_UNSPECIFIED = 0; SESSION_LIVENESS_LIVE = 1; SESSION_LIVENESS_UNREACHABLE = 2; SESSION_LIVENESS_WAS_LIVE = 3; SESSION_LIVENESS_STOPPED = 4; }` and `SessionEntry.liveness = 46`, copied in `read_and_enrich_own_sessions` and the peer forwarding.

## Boundaries

This node does **not**:
- touch the web (n4);
- write the run record (n1 owns it);
- change probes, backoff caps, or what ends an agent;
- change the project-home `running` answer or the orchestrator tools, which keep reading `LIVE`.

## Placement

**Streak:** `#live-truth`, n3 of 5.
**Unit:** stack `agent-run-record`, position 3 of 5 (n1 · n2 · **n3** · n4 · n5).
**Base:** `feature/live-truth/resume-progress` (n2).
**Why stacked:** `WAS_LIVE` reads n1's `agent_run_on`, and its test needs n1's forwarder to have written `running`. It sits above n2 only because of the flattening.

## Dependencies

What each node below delivers that this one consumes. These surfaces are **theirs**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 agent-run-record (#1180) | `tddy_changeset::agent_run_record::{agent_run_on, AgentRun}`, and the forwarder writing `running` on a main start | `session_reader` reads `agent_run_on` to tell `WAS_LIVE` from `STOPPED` | write or clear the record, or change `AgentEnd` |

## Draft PR contract

The first push is:
- the proto enum and field;
- `LiveSessions::{unreachable, may_be_running}`;
- `unreachable_agent_sessions()`;
- `SessionEntry.liveness` with `// TODO(liveness-states): implement` derivations;
- the failing tests below.

## Green wave

**Wave:** 2 of 3.
**Greenable independently:** after n1 is green. The `WAS_LIVE` acceptance test needs n1's forwarder behaviour. The watcher and `UNREACHABLE` tests need only this node.
**Concurrent with:** n4. It needs only this node's published proto field.
**Blocks:** n4 (surface only) and n5 (through n4).

## Scope

- [x] The watcher keeps separate held-alive and unreachable sets, with no grace-release.
- [x] The live set excludes unreachable; the unreachable set is reported.
- [x] Listing derives `liveness`; `is_active` = `LIVE`.
- [x] Branch ownership and the soft-delete refusal read `may_be_running`.
- [x] Proto field copied through ListSessions, WatchSessions and peer forwarding.
- [ ] `session-liveness.md` rule rewritten (at wrap).

## Technical Changes

### State A

- `watched_sessions()` (`tmux_reattach.rs:64-72`) feeds the live set (`terminals.rs:165`).
- The watcher loop (`tmux_reattach.rs:148-226`) holds a session through 900 s of failed probes.
- `session_reader.rs:104` sets `is_active` from the live set.

### State B

| Session | `liveness` | `is_active` |
|---|---|---|
| Nothing can be asked about it | `UNREACHABLE` | false |
| It answers alive | `LIVE` | true |
| It is recorded running but nothing holds it | `WAS_LIVE` | false |

### Delta

Per the Responsibility section.

## Implementation Milestones

- [x] Watcher tests: errored start → unreachable, alive → held, error → unreachable, gone → ended.
- [x] `live_agent_sessions` excludes unreachable, and `unreachable_agent_sessions` lists it.
- [x] Reader derives all four states.
- [x] Branch conflict on an `UNREACHABLE` owner.
- [x] A restarted daemon with an unreachable target lists `UNREACHABLE`, then `LIVE` once the target answers.

## Testing Plan

- `tddy-cli-sessions/tests/tmux_reattach.rs` over `FakeTmuxLocation`.
- Reader unit tests in `tddy-session-activity`.
- Daemon acceptance tests in `tddy-session-lifecycle/tests/session_liveness_acceptance.rs` and `remote_target_tmux_reconnect`, with a stand-in target that can be switched unreachable.

## Acceptance Tests

| Test | File |
|---|---|
| `daemon_start_leaves_an_unreachable_target_and_watches_it` (expectation reversed: unreachable, not active; then live once reachable) | `packages/tddy-session-lifecycle/tests/remote_target_tmux_reconnect/mod.rs` |
| `a_restarted_daemon_lists_a_session_recorded_running_that_nothing_holds_as_was_live` | same |
| `a_watcher_that_cannot_ask_its_target_holds_the_session_unreachable_not_live`, `an_unreachable_session_turns_live_once_its_target_answers_alive`, `a_live_session_turns_unreachable_when_its_target_stops_answering`, `a_client_that_drops_while_its_target_cannot_be_asked_leaves_its_session_unreachable_not_live` | `packages/tddy-cli-sessions/tests/tmux_reattach.rs` |
| the four states, plus `a_branch_claim_of_a_session_held_unreachable_counts_as_possibly_running` | `packages/tddy-session-activity/tests/session_liveness_states.rs` |

Unit and integration tests:

| Test | File |
|---|---|
| `a_watcher_that_cannot_ask_its_target_holds_the_session_unreachable_not_live`, `an_unreachable_session_turns_live_once_its_target_answers_alive`, `a_live_session_turns_unreachable_when_its_target_stops_answering`, `a_client_that_drops_while_its_target_cannot_be_asked_leaves_its_session_unreachable_not_live` | `packages/tddy-cli-sessions/tests/tmux_reattach.rs` |
| `unreachability_never_releases_into_live` (the grace-release test, rewritten: there is no release) | `packages/tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs` |
| `a_session_held_while_unreachable_may_be_running_but_is_not_live`, `a_union_keeps_both_snapshots_unreachable_sessions` | `packages/tddy-daemon-kernel/src/live_sessions.rs` |
| `may_be_running_includes_unreachable` — folded into `a_session_held_while_unreachable_may_be_running_but_is_not_live` | `packages/tddy-daemon-kernel/src/live_sessions.rs` |
| the six `session_liveness_states` tests | `packages/tddy-session-activity/tests/session_liveness_states.rs` |

## Technical Debt & Production Readiness

- **Acceptance-test review:** the operator waived the per-node review for nodes 3–5 ("finish the remaining ones without stopping", 2026-12-08).
- **Existing tests this node changes on purpose:**
  - `tmux_reconnect::daemon_start_leaves_an_unreachable_target_and_watches_it` now expects `is_active: false` and `UNREACHABLE` (the 15-minute live hold is superseded).
  - The in-crate `tmux_reattach::tests::an_unreachable_watcher_releases_its_hold_after_the_grace_without_ending_the_agent` must be rewritten in green. There is no grace-release any more.
  - `tmux_reattach::a_stop_without_hold_releases_a_session_a_watcher_holds_while_its_target_cannot_be_asked` waits for the watcher's **unreachable** hold (the live hold it waited for is the superseded `#target-reconnect` behaviour); its intent — a stop without a hold releases what the watcher holds — is unchanged, and the release covers the unreachable set too.
  - `claude_cli_tmux_reattach_acceptance::a_tmux_run_agent_whose_client_detached_lists_active_while_the_daemon_watches_it` waits for the watcher's first probe: a watcher begins unable to say whether its agent lives, so a detached agent lists `UNREACHABLE` for up to one probe interval before it reads live. The in-crate `WatchBackoff` grace tests are rewritten for the same reason — the grace is gone from the cadence.
- **The branch-conflict acceptance test was narrowed** to the claim level (`a_branch_claim_of_a_session_held_unreachable_counts_as_possibly_running`). Building an unreachable owner inside `session_branch_conflict_acceptance` needs a target harness that suite lacks.

## Red state (contract commit)

| Test | Fails with |
|---|---|
| `live_sessions::liveness_tests` (2) | `with_unreachable` records nothing |
| `session_liveness_states` (3 of 6) | `Stopped` read where `Unreachable` or `WasLive` was wanted; the unreachable claim reads inactive (3 guards pass: live, ended, no record) |
| `tmux_reattach` watcher-state tests (4) | `(live, unreachable) = (false, false)`: `unreachable_agent_sessions` is empty |
| `tmux_reconnect::daemon_start_leaves_an_unreachable_target_and_watches_it` | listed active, not `UNREACHABLE` |
| `tmux_reconnect::a_restarted_daemon_lists_a_session_recorded_running_that_nothing_holds_as_was_live` | `STOPPED`, not `WAS_LIVE` |

## Decisions & Trade-offs

- **Supersedes `#target-reconnect`'s 15-minute live hold.** The operator decided on 2026-12-07 that "cannot be asked" is never "live". The watcher still probes forever, so a target that answers alive turns `LIVE` within one probe.
- **Some consumers stay conservative.** Branch ownership and the soft-delete refusal treat `UNREACHABLE` as possibly running, so a start cannot take the branch of an agent that may still run on its target.
- **Complexity 5 warning.** The boundary was checked: splitting the watcher change from the listing would leave `is_active` false with no state to tell an unreachable session from a stopped one in between. That is a worse intermediate state than one larger node.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

**Validated 2026-12-08, scoped to the touched packages (local gates only; the full workspace run is CI's):**

| Gate | Result |
|---|---|
| `cargo check` over tddy-cli-sessions, tddy-daemon-kernel, tddy-session-activity, tddy-agent-launch, tddy-daemon-rpc, tddy-session-lifecycle (with tests) | ✅ clean |
| `cargo clippy` over the same, `--tests -- -D warnings` | ✅ clean |
| `cargo fmt -p <each>` | ✅ applied |
| `--test tmux_reattach` (9, incl. the 4 new watcher-state tests and the rewritten release test) | ✅ pass |
| `--test session_liveness_states` (6) | ✅ pass |
| `--lib live_sessions` (6, incl. the 2 new `may_be_running`/union tests) | ✅ pass |
| `--test remote_target_session_acceptance` (51, incl. the reversed unreachable expectation and the was-live test) | ✅ pass |
| `--test claude_cli_tmux_reattach_acceptance` (17, incl. the one-probe-window adaptation) | ✅ pass |
| `--test session_liveness_acceptance` (10), `--test tool_session_liveness_acceptance` (6), `--test cli_harness_tmux_acceptance` (8) | ✅ pass |
| `--lib session_list` (4) | ✅ pass |

**Stack boundary (base `origin/master`):** leak check clean — `origin/master..HEAD` is this PR's two commits plus green; no deletions; every touched package is one the changeset names. No `TODO(liveness-states)` stub remains.

## TODO

- [x] Record initial discovery (`2026-12-07-liveness-states-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
