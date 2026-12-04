# Changeset: roster hosts emit watchable `host` activities

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — more than one crate (kernel, session-activity, host-roster hook, tool-engine, tools, automations, telegram-control), ordering semantics (debounce, one event per transition)
**Streak**: `#host-roster` 8/10 — `feature/host-roster/host-activities`
**PR**: [#1127](https://github.com/uppin/tddy-coder/pull/1127) (draft)

## Initial Discovery

[2026-12-04-host-roster-host-activities-initial-discovery.md](./2026-12-04-host-roster-host-activities-initial-discovery.md)
— Exploration 3 § 6 (adding an activity kind) and Exploration 2 § Q4 (#1089) are the State A sources.

## Affected Packages

- **tddy-daemon-kernel**: `SessionNotificationSource::Host`
- **tddy-session-activity**: `WatchKind::Host` (`"host"`), new `host_activity.rs`, DTO + `From` impls, `streams.rs` arm, own-activity rule
- **tddy-host-roster**: the producer hook (publishes on the bus from `RosterUpdate`s and lifecycle-task endings)
- **tddy-tool-engine**: `WATCH_KINDS`, `CreateSessionWatch` description
- **tddy-tools**: `monitor_cli.rs` kinds help
- **tddy-automations**: `limits.rs` (an event trigger may name `host`)
- **tddy-telegram-control**: the skip arm
- **tddy-daemon-rpc**: `watch_wake.rs` (a `host` event wakes an idle owner)
- **tddy-daemon**: wiring (bus into the roster)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md)
- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) § Watching sessions

## Summary

One new watch kind `host`, carrying a sub-type: `shutdown_scheduled`, `shutdown_extended`,
`shutdown_cancelled`, `added_manually`, `started`, `stopped`, `unreachable`, `reachable`,
`lifecycle_task_finished`, `lifecycle_task_failed`. Derived by diffing n4's successive roster views
and from lifecycle-task endings; delivered to the roster's owner session.

## Responsibility

- `SessionNotificationSource::Host`; `WatchKind::Host` in `ALL`, `as_str` (`"host"`), `parse`,
  `of_parts`; the DTO variant and both `From` impls; `streams.rs` → `Unspecified`; the telegram skip arm.
- (moved to `tddy-host-roster`, see below) — `HostEvent` (the ten sub-types with their fields),
  `host_event_text(&HostEvent) -> String`, `host_activity(session_id, &HostEvent) -> SessionNotification`,
  `diff_roster_views(previous, current, now, debounce: &mut UnreachableDebounce) -> Vec<HostEvent>`,
  `UnreachableDebounce`, `DEFAULT_UNREACHABLE_DEBOUNCE_MS` (15 s, as #1089).
- **`tddy_host_roster::activity` (revised before the red commit, approved 2026-12-04)** holds `HostEvent`,
  `HostRef`, `host_event_text`, `host_activity`, `diff_roster_views`, `UnreachableDebounce`,
  `DEFAULT_UNREACHABLE_DEBOUNCE_MS`, `SessionOwners` and `HostActivityPublisher` — beside the roster views it
  diffs, so `tddy-session-activity` gains no dependency on the roster crate (the roster crate gains
  `tddy-session-activity` + `tddy-daemon-kernel`).
- `tddy_host_roster::HostActivityPublisher` — subscribes to `RosterUpdate`s and to lifecycle-task
  endings (registry events filtered by `host_start`/`host_stop` kinds and roster hosts), publishes.
- `WATCH_KINDS`, the `CreateSessionWatch` description, monitor help, automations limits, wake rule.

## Boundaries

- No change to the roster's state model or poller (n4) or to lifecycle providers (n3, n7).
- No proto enum value (activity kinds are Rust-only today; the wire stays `Unspecified`, as #1089).
- No tools (n9) or UI (n10).

## Placement

**Streak:** `#host-roster` — n8 of 10
**Unit:** stack `task-log` — position 8 of 10 (n1 · … · n7 · **n8** · n9 · n10)
**Base:** `feature/host-roster/coder-schedule` (n7)
**Why stacked:** diffs n4's real roster updates (behaviour) over n3's state types. Above n7 only
because the stack is a line.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n4` host-roster | `HostRoster::subscribe`, `RosterUpdate{previous, current, manual_add}`, `RosterHostView`, `Reachability` | the publisher diffs each update; the acceptance test drives a real roster with a manual clock | change the roster, its cadences or its store |
| `n3` coder-lifecycle | `HostLifecycleState{power, shutdown_at_unix_ms}`, `HostPower`, `HOST_START_TASK_KIND`/`HOST_STOP_TASK_KIND` | the diff reads power and deadline; task endings are recognised by kind | change the port |
| `n1` task-log | `TaskRegistry::subscribe_list` events, `TaskHandle::{labels, status}` | lifecycle-task endings | change tasks |

## Draft PR contract

First push: the kind variants in every listed place, `host_activity` types and signatures (bodies
`// TODO(host-activities): implement`), `HostActivityPublisher` skeleton, and the failing tests below.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n4 is green — the publisher test drives n4's real roster (behaviour
need). The pure diff tests need nothing.
**Concurrent with:** n7, n9, n10
**Blocks:** nothing

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] Kind plumbing in every listed place (in the red commit — exhaustive matches force it)
- [ ] `HostEvent`, text, notification
- [ ] Diff with unreachable debounce, one event per transition
- [ ] Publisher over roster updates + task endings
- [ ] Wake + monitor help + automations limits

## Technical Changes

### State A

#1089: `SessionNotificationSource::CodebaseConnection`, `WatchKind::CodebaseConnection`,
`codebase_connection.rs` (debounced transitions, text forms, own-activity exception in the matcher).
Kinds listed in: kernel enum, `storage/dto.rs`, `session_watches/matcher.rs`, `streams.rs`,
telegram-control, tool-engine `WATCH_KINDS`, `tddy-tools/src/monitor_cli.rs`,
`tddy-automations/src/limits.rs`, `watch_wake.rs`.

### State B

```rust
pub enum HostEvent {
    ShutdownScheduled { host: HostRef, at_unix_ms: u64, previous_unix_ms: Option<u64> },
    ShutdownExtended  { host: HostRef, at_unix_ms: u64, previous_unix_ms: u64 },
    ShutdownCancelled { host: HostRef, previous_unix_ms: u64 },
    AddedManually     { host: HostRef },
    Started { host: HostRef }, Stopped { host: HostRef },
    Unreachable { host: HostRef, reason: String }, Reachable { host: HostRef, away_ms: u64 },
    LifecycleTaskFinished { host: HostRef, task_id: String, kind: String, exit_code: i32 },
    LifecycleTaskFailed   { host: HostRef, task_id: String, kind: String, message: String },
}
pub struct HostRef { pub host_id: String, pub label: String, pub kind: String }
```

Text forms: `host <label> (<kind>) shutdown scheduled for 18:30`, `… shutdown extended to 18:30 (was
17:30)`, `… shutdown cancelled (was 17:30)`, `… added to the roster`, `… started`, `… stopped`, `…
unreachable: <reason>`, `… reachable again after 3m`, `… start task <id> finished (exit 0)`, `… stop
task <id> failed: <message>`. An entry that leaves the roster emits nothing; an automatic entry that
appears emits nothing. `Started`/`Stopped` fire on reaching the power state, not on `Starting`.
Delivered to the roster's owner as its own activity (own-activity exception like `codebase_connection`).

### Delta

As listed under Affected Packages; new file `tddy-session-activity/src/host_activity.rs`,
`tddy-host-roster/src/activity.rs`.

## Implementation Milestones

- [ ] Kind plumbing
- [ ] Event + text + diff + debounce
- [ ] Publisher + wiring
- [ ] Wake/help/limits

## Testing Plan

Pure unit tests of `diff_roster_views` (table of previous/current pairs); an acceptance test driving a
real `HostRoster` (n4) with fake lifecycle states and a manual clock, a real `TaskRegistry`, and a real
`SessionNotificationBus` + watch matcher; no daemon.

## Acceptance Tests

**tddy-host-roster** — `packages/tddy-host-roster/tests/host_activity_diff_acceptance.rs`
- `a_deadline_moving_later_emits_one_shutdown_extended_with_the_old_and_new_times`
- `a_deadline_appearing_emits_shutdown_scheduled_and_disappearing_emits_shutdown_cancelled`
- `reaching_running_and_stopped_emits_started_and_stopped_once_each`
- `a_host_failing_its_probe_past_the_debounce_emits_one_unreachable_with_the_reason`

**tddy-host-roster** — `packages/tddy-host-roster/tests/host_activity_publisher_acceptance.rs`
- `a_manual_add_emits_added_manually_and_an_automatic_entry_appearing_emits_nothing`
- `a_lifecycle_task_ending_emits_finished_or_failed_with_the_task_id`
- `a_change_made_outside_tddy_is_seen_on_the_next_poll`

**tddy-session-activity** — unit tests in `src/session_watches/matcher.rs` (pass in the red commit: the kind
plumbing is forced by exhaustive matches and implemented with it)
- `host_is_a_kind_the_tools_take_and_a_host_record_is_a_host_event`
- `the_roster_owners_self_watch_on_host_hears_its_hosts_and_a_watch_on_other_kinds_does_not`

## Technical Debt & Production Readiness

_(populated during development)_

**Red-step baseline (2026-12-04):** clippy `--all-targets --no-deps -D warnings` clean on tddy-host-roster,
tddy-session-activity, tddy-daemon-kernel, tddy-automations, tddy-tool-engine, tddy-telegram-control — with
`-A unused-imports` for the pre-existing master lint in `tddy-session-activity/src/session_deletion.rs:10`;
`cargo check -p tddy-daemon-rpc -p tddy-tools` passes. Red: 7 host-roster tests at `TODO(host-activities)`;
the kind-tie tests in tddy-tool-engine and tddy-automations pass.

## Decisions & Trade-offs

- **One kind with sub-types** (operator, 2026-12-04) — the ten events share a subject (a roster host).
- **`reachable` pairs `unreachable`** so a watcher can tell a recovery from silence; it was not in the
  item's list but follows #1089's connected/disconnected pair.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-host-activities-initial-discovery.md`)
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
