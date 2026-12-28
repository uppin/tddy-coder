# Changeset: Watch-stream lease lapse race — the wake could take the prompt the next answer had to carry

**Date**: 2026-12-28
**Status**: ✅ Complete
**Type**: Bug Fix
**Complexity**: 1 — one package, test-only change, acceptance tests

## Affected Packages

- **tddy-daemon-rpc**: [tests/project_home_watch_stream_acceptance.rs](../../packages/tddy-daemon-rpc/tests/project_home_watch_stream_acceptance.rs) — the forcing test and the restructured flaky test. No production code changed.

## Related Feature Documentation

- [PRD-2026-11-17-session-watch-monitor](../ft/daemon/1-WIP/PRD-2026-11-17-session-watch-monitor.md)
- `#activity-wake` 4/5 (a lapsed stream's lease returns what it did not acknowledge to **both** the wake and the tool answers)

## Summary

`events_after_the_last_acknowledgement_return_to_answers_and_the_wake_once_the_lease_lapses` failed intermittently under host load: the answer carried `[]` where `["req-2"]` was expected. The race was in the test, not in the lease code: the test left the orchestrator idle with the wake armed during the whole lapse window, so the wake — legitimately eligible once the lease lapses — could take the unacknowledged prompt before the tool answer did. The fix restructures the test so the wake cannot compete during that window; a new forcing test pins the wake-first interleaving that lost the prompt.

## Background

The failing test builds a world with `A_SHORT_LEASE` (500 ms), has the stream print and acknowledge the child's first prompt (`req-1`), publishes `req-2`, sleeps 900 ms of real time past the lease, and asserts the next tool answer carries `["req-2"]`. It passed an hour earlier and failed with three Bazel builds loading the host.

## Technical Changes

### State A (Current)

- The stream's last call (the acknowledgement) renews the lease to `now + 500 ms` wall-clock (`lease_until_unix_ms`, `tddy-session-activity` `session_watches/stream.rs`).
- Every bus publication cues the waker; a cue arms a settle (50 ms) for every idle orchestrator holding a waking watch (`tddy-daemon-rpc` `exec_tool/watch_wake.rs`, `arm_settles`). The wake judges the lease at its **own execution time** (`deliver_wake_with` → `streamed_watch_ids(owner, now)`), pastes what is pending and commits the position past it.
- The flaky test reported the orchestrator `Done` **before** starting the stream, so throughout the lapse window the orchestrator was idle and the watch (`wake_when_idle: true`) was wake-armed on every cue.

### State B (Target)

- Same production behaviour — no production code changed. The flaky test keeps the orchestrator **mid-turn** (`Running`) until after the answer assertion, so `try_wake` refuses at `is_idle_now` before it can touch the delivery, and whatever the lapse hands back can only ride the answer. It reports `Done` only before `req-3`, where the wake channel is asserted to work again.
- A new forcing test (`a_wake_that_fires_once_the_lease_has_lapsed_takes_the_unacknowledged_prompt_and_the_answer_carries_nothing`) drives the losing interleaving deterministically: after the lease lapses a cue reaches the waker, the wake pastes the unacknowledged prompt, and the next answer carries nothing — the design behaviour ("returns to both") the flaky test raced against.

### Delta

#### tddy-daemon-rpc
- **Tests**: restructured `events_after_the_last_acknowledgement_return_to_answers_and_the_wake_once_the_lease_lapses`; added the forcing test. Nothing else.

## Diagnosis (step 1)

The race is **in the test**, not in the lease code. Exact interleaving that loses `req-2`:

1. The ack call renews the lease until `t_ack + 500 ms` wall-clock; no later call ever renews it (the test's stream calls use `timeout_ms: 0` and `settle_ms` defaults to 0, so none is held and the `RENEW_TICK` loop never runs).
2. `req-2` is published; its cue arms a wake at `+50 ms` for the idle orchestrator.
3. Under load the wake's `deliver_wake_with` executes **after** `t_ack + 500 ms` (the time between the lease's last renewal and the publish stretches with the answer encoding and disk reads, and the spawned wake task is scheduled late): the watch is no longer streamed, the wake pastes `req-2` and commits the position past it.
4. The next tool answer (`ListProjectSessions` → `take_delivery`) finds nothing pending → the assertion at line 481 sees `[]`.

The lapse itself is judged on the same wall clock that renews the lease (`tddy_daemon_kernel::now_unix_ms()` on both sides), and the 900 ms sleep puts the answer ≥ 400 ms past the lapse — that margin cannot be lost to scheduling, because nothing renews the lease in between. What the test got wrong is leaving the second, legitimate consumer (the wake) eligible in that window.

The sibling suite `project_home_watch_wait_windows_acceptance.rs` was checked for the same race and has none: its short-lease tests create their watches **without** `wake_when_idle`, so no wake can compete for what the lapse hands back.

## Forcing test (step 2) and why it is not red on master

`a_wake_that_fires_once_the_lease_has_lapsed_takes_the_unacknowledged_prompt_and_the_answer_carries_nothing` forces the interleaving deterministically, without load: the stream acknowledges `req-1` and stops, `req-2` is published, the lease is waited out, and a cue (the orchestrator reporting again) reaches the waker only once the lease has lapsed — the wake pastes `req-2` and the answer carries nothing, every time.

It **passes on master**, and that is the point: the interleaving it pins is current, intended behaviour — a lapsed stream's unacknowledged prompt returns to *both* channels, and whichever acts first takes it. The race lived in the flaky test's assumption that the answer acts first, so no red-on-master test exists without changing intended production behaviour. The red evidence for the fix is the single observed failure of the original test (the answer carrying `[]` at line 481, with the host loaded by three Bazel builds, on code that had passed an hour earlier); the pre-fix `--runs_per_test=30` measurement at a load average of 29 to 46 passed 30/30 — the race needs heavier load to show. Decided by the agent (no operator approval gates); also recorded in the PR's `## Decisions`.

## Fix (step 3)

Test-only, in the layer the race lives in. The flaky test no longer depends on the wake losing a race it was never meant to run: the orchestrator stays mid-turn through the answer assertion, so the wake cannot deliver, and the wake channel is exercised afterwards on `req-3`, where nothing competes. No sleep was lengthened, no lease changed, no fallback added.

## Implementation Milestones

- [x] Diagnosis written down (above)
- [x] Forcing test committed first ([3d8b50301]; its commit message names the pre-fix 30-run measurement the red evidence — wrong, it passed 30/30; the single observed failure is the red evidence, corrected here and in the PR body — the commit is never amended)
- [x] Race fixed in the test
- [x] 30x proof on the original target and the sibling target

## Acceptance Tests

### tddy-daemon-rpc
- [x] **Acceptance**: `a_wake_that_fires_once_the_lease_has_lapsed_takes_the_unacknowledged_prompt_and_the_answer_carries_nothing` — the wake-first interleaving, deterministic (`tests/project_home_watch_stream_acceptance.rs`)
- [x] **Acceptance**: `events_after_the_last_acknowledgement_return_to_answers_and_the_wake_once_the_lease_lapses` — restructured, no longer races the wake (`tests/project_home_watch_stream_acceptance.rs`)

## Testing Plan

### Testing Strategy

**Test Level**: Acceptance (real exec-tool calls against the in-process daemon host, as the suite already does). The 30x repetitions stand in for the load that surfaced the race.

## Validation Results

### 30x before/after (step 4)

- **Before the fix**: the one observed failure — the answer carrying `[]` at line 481, with the host loaded by three Bazel builds, on code that had passed an hour earlier. The pre-fix `scripts/bazel-run.sh test --disk_cache= --runs_per_test=30 --nocache_test_results //packages/tddy-daemon-rpc:test-project_home_watch_stream_acceptance` at a load average of 29 to 46 passed **30/30** — the race needs heavier load to show, which is why the single failure is the red evidence, not that measurement.
- **After the fix**, same command, same target (now carrying the restructured test and the forcing test): `PASSED` — `Stats over 30 runs: max = 2.8s, min = 1.6s, avg = 2.3s` — **30/30 passed**.
- **Sibling suite**, same command on `//packages/tddy-daemon-rpc:test-project_home_watch_wait_windows_acceptance`: `PASSED` — `Stats over 30 runs: max = 3.6s, min = 1.8s, avg = 2.9s` — **30/30 passed**.

### Scoped gates

- `scripts/bazel-run.sh build --disk_cache= //packages/tddy-daemon-rpc:all` — completed successfully (scoped to the touched package).
- `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:guard_test //tools/flat-dependencies:lines_test` — 2/2 pass.
- `scripts/bazel-lint.sh //packages/tddy-daemon-rpc:all` — clean.
- `rustfmt --edition 2021 --check <changed .rs files>` — clean.
- `bash scripts/run-ci-script-checks.sh` — exit 0 (64 script tests passed; `vite-prebundle.test.ts` not run, host-only, as expected; generated-code check up to date).

## Decisions & Trade-offs

- **Test-only fix; no production change.** The lease code, the wake and the answer deliveries implement "returns to both" as designed; the flaw was the test leaving the wake eligible while asserting the answer wins. Alternatives: inject a clock into the daemon wiring to lapse the lease without real time (rejected — large surface for no behavioural gain; the 900 ms wall-clock margin against the 500 ms lease is judged on one clock and cannot be lost to scheduling), or make the answer channel systematically win over the wake (rejected — a design change to a race the feature doc resolves as "whichever acts first").
- **The forcing test is not red on master** — see the section above; recorded here and in the PR's `## Decisions` because the brief's step 2 assumed a red commit was possible.

## Left over

- `//packages/tddy-coding-subagent:test-permission_frames_acceptance` fails intermittently on master (a permission answer lost when agent-finished arrives first); another session is fixing it. Not touched here.

## References

- `docs/ft/daemon/1-WIP/PRD-2026-11-17-session-watch-monitor.md`
- `packages/tddy-session-activity/src/session_watches/stream.rs` — the lease
- `packages/tddy-daemon-rpc/src/exec_tool/watch_wake.rs` — the waker
- `packages/tddy-daemon-rpc/src/exec_tool/watch_events.rs` — the answer channel
