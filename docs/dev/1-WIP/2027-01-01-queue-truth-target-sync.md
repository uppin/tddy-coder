# Changeset: Item state from a Coder target — a state file read by short, independent reads, and a stalled hook follower made visible

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — a second delivery path over a target's remote shell, staleness detection with a clock, several packages, and the report-file format is a new contract the target side writes
**Snapshot mode:** full
**Streak:** `#queue-truth` n5/12 — branch `feature/queue-truth/target-sync`
**Implementer sizing:** [G] Sonnet · xhigh · [W] Opus · medium

## Affected Packages

- `tddy-work-queue` (+ `rules`, `api`)
- `tddy-daemon`
- (`tddy-agent-launch` read only)

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-target-sync.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-target-sync.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-target-sync-initial-discovery.md`](2027-01-01-queue-truth-target-sync-initial-discovery.md)

## Summary

A Coder target runs no daemon: its hooks and `tddy-tools send` append to `.tddy/hooks.log`, which the daemon holding the session reads through one long-lived stream over `coder ssh` — the stream that stalled on 2027-01-01. This node gives item state a path that does not depend on that stream: the target side keeps a **state file** (`.tddy/item-state.json`, rewritten whole and atomically, latest state wins), and the holding daemon reads it with **short, independent, time-bounded reads** through the session's remote shell (every 15 s and on every follower line), applying what changed through n1's door (and n4's route when the queue is on another daemon). The same read measures `hooks.log` against the follower's offset: a follower behind for more than 60 s, or reads failing for more than 2 minutes, set a `session.events` danger signal on the item — *events stalled since HH:MM* — and announce it to the operator, so a silent stall is no longer silent.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- On a target, hooks are shell one-liners appending `<event>\t<token>\t<payload>` to `.tddy/hooks.log` (`tddy_core::REMOTE_HOOK_LOG`); `RemoteHookFollower` (`tddy-agent-launch/src/remote_hook_follower.rs`) follows it with one `exec_streamed` and reopens when the stream ends — but a stream that stays open and delivers nothing is indistinguishable from a quiet agent.
- `tddy-tools send` on a target is the same append (`REMOTE_MESSAGE_EVENT`).
- 2027-01-01: the follower was not restarted on a lazy re-attach; one stalled; nine hours of events lost, nothing reported (fix PR separate: `fix/remote-session-events-relay`).
- Nothing reads a target's state independently of the follower.

**State B:**

- Target-side state file `.tddy/item-state.json`: `{ version, written_at, signals: [{key, text, tone}] }`, written atomically (temp + `mv`) by the target's report command (n11 writes reports into it; n5 defines the format and its reader).
- `TargetStateReconciler` (`tddy-work-queue/src/state_sync/target.rs`) over a `TargetFiles` port (`read_state_file`, `hook_log_size`, each one bounded exec) and the follower's offset (a `FollowerProgress` port): diffs the file against what it last applied, writes changes through the door (or n4's route).
- Staleness rule (`rules/src/target_staleness.rs`): follower behind > 60 s, or reads failing > 2 min → `session.events` danger signal + operator attention; cleared (with a recovery announcement) when both recover.
- The daemon fills the ports from the session's `RemoteShell` and the follower's `FollowOffset` (`tddy-daemon/src/runtime/queue_state_sync.rs`, adapter; the follower itself is not edited).

## Scope

- [ ] **Format**: the target state file and its parser (versioned, refusing unknown versions loudly).
- [ ] **Reconciler**: periodic + on-line bounded reads, diff, apply through the door / route.
- [ ] **Staleness**: follower lag and read failure → item signal + operator notification, and recovery.
- [ ] **Wiring**: ports filled from the remote shell and the follower offset.
- [ ] **Docs**: remote-hooks PRD area and `pr-stacking.md` § Item state from a target.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/target_item_state.rs (+ `lib.rs` mod line, `tddy-changeset/api/mod.rs` re-export)` | new — the state file format and its parser | none |
| `packages/tddy-work-queue/rules/src/target_staleness.rs` | new — staleness rule | none |
| `packages/tddy-work-queue/api/state_sync.rs` | edit — `TargetFiles`, `FollowerProgress` ports (n1's file; additions only) | none |
| `packages/tddy-work-queue/src/state_sync/target.rs` | new — reconciler | none |
| `packages/tddy-work-queue/tests/target_sync_acceptance.rs` | new | none |
| `packages/tddy-daemon/src/runtime/queue_state_sync.rs` | edit — adapters over `RemoteShell` and the follower offset | none (verify) |
| `packages/tddy-agent-launch/src/remote_hook_follower.rs` | read only — exposes its `FollowOffset`; an accessor may be needed | P10/P13/P29/P34 (late) if edited — pass 2 avoids the edit when an accessor exists |

## Responsibility

- Owns the target state file format and its reader.
- Owns `TargetStateReconciler`, the `TargetFiles` and `FollowerProgress` ports, and the `session.events` key.
- Owns the staleness rule and its operator announcement.

## Boundaries

- Does not fix or restart the hook-log follower (separate fix PR `fix/remote-session-events-relay`); it only makes a stall visible.
- Does not write reports into the state file — the target's report command is n11's; this node defines the format and reads it.
- Does not route between daemons (n4); it calls n4's route when the queue is elsewhere, through the door.
- Does not move lifecycle off hooks: lifecycle for a target session still arrives through the follower; a stall is what this node surfaces.

## Placement

**Streak:** `#queue-truth` — n5 of 12
**Unit:** stack `state-sync` — position 3 of 10 (n1 · n4 · **n5** · n6 · n7 · n8 · n9 · n10 · n11 · n12)
**Base:** `feature/queue-truth/cross-host-sync` (n4)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1 (and n4 in the line): it writes through n1's door; its tests inject the route, so n4 is a line neighbour, not a behaviour need.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door, `ItemSignal`, publisher | writes `session.events` and the file's signals | change the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_changeset_format::target_item_state::{TargetStateFile, TargetSignal, TargetStateError, parse_target_state, TARGET_STATE_FILE, TARGET_STATE_VERSION}`; `tddy_work_queue_rules::target_staleness::{FeedWatch, FeedObservation, FeedChange, FOLLOWER_LAG_LIMIT, READ_FAILURE_LIMIT, SESSION_EVENTS_KEY}`; the `TargetFiles`, `FollowerProgress` and `FeedAnnouncer` ports; `TargetStateReconciler`/`TargetStateParts` — bodies `TODO(target-sync)`; failing tests. The daemon adapters (remote shell, follower offset) are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — the tests use an in-memory target (file contents, log size, follower offset, injected clock)
**Concurrent with:** n4, n6, n7, n8, n9, n10 (wave 2)
**Blocks:** n11 `session-reports` (a report from a Coder target is written to this file and read by this reconciler)
**Flat-deps gate:** none expected — tddy-work-queue and tddy-daemon runtime; if the follower offset needs an accessor in `tddy-agent-launch`, the late rows P10/P13/P29/P34 apply.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_coder_target_sessions_state_file_reaches_its_item`** — `packages/tddy-work-queue/tests/target_sync_acceptance.rs`
  In-memory target file with `report.status` → applied through the door; one change, one activity.
- **`an_unchanged_state_file_writes_nothing`** — `packages/tddy-work-queue/tests/target_sync_acceptance.rs`
  Second read, same file: no write.
- **`a_follower_behind_the_hook_log_for_a_minute_marks_the_item_events_stalled`** — `packages/tddy-work-queue/tests/target_sync_acceptance.rs`
  Log size 4 096, follower offset 1 024, clock +61 s → `session.events` danger 'events stalled since …' and one operator attention notification.
- **`a_caught_up_follower_clears_the_stall_and_announces_recovery`** — `packages/tddy-work-queue/tests/target_sync_acceptance.rs`
  Offset reaches the size → signal cleared, one recovery notification.
- **`reads_failing_past_two_minutes_are_announced`** — `packages/tddy-work-queue/tests/target_sync_acceptance.rs`
  `TargetFiles` errors for 121 s → stall signal naming the read error.
- **`a_state_file_of_an_unknown_version_is_refused_loudly`** — `packages/tddy-changeset/format/tests/target_item_state_unit.rs`
  Parse error names the version; nothing applied.

## Green steps

1. `/pr-stack-rebase` onto n4's tip (its line predecessor); confirm n1's tests pass (behaviour need).
2. Format + staleness rules (pure, unit).
3. Reconciler over the two ports, applying through the door; acceptance.
4. Daemon adapters: `TargetFiles` from the session's `RemoteShell` (`exec` with a timeout, one command per read), `FollowerProgress` from the follower's offset — without editing the follower if an accessor exists.
5. Docs.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The state file's format lives in `tddy-changeset-format`**, beside the other session file formats. That crate already has `serde_json`, and the rules crate has it only as a dev-dependency, so no dependency changes and no `Cargo.lock` repin.
- **The reconciler writes through the `QueueStateSync` port.** When the queue is on another daemon, the daemon wiring hands it cross-host-sync's router behind the same port, so this node never names a transport.
- **How it reaches the queue's host from a Coder target, where no daemon runs (operator's question):** the target writes a whole-state file; the daemon that holds the session (the one running `coder ssh`) reads it with short, independent, time-bounded reads — never the long-lived follower stream — and applies it through the door, locally or over n4's direct daemon route. Nothing on the target has to reach anything.
- **State file, not an append log** — latest state wins, so a missed read loses nothing; the follower's stream is history, the file is state.
- **Surface the stall, don't fix the follower** — the fix is its own PR; this node guarantees a stall cannot be silent again.
- Alternative considered: the target pushes to the daemon (reverse tunnel / HTTPS with a session token) — needs network reach and credentials on the target; refused as heavier and outside this streak.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-target-sync-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
