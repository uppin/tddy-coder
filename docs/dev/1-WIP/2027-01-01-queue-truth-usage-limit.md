# Changeset: A session stopped by a usage limit is marked on its item and wakes the orchestrator

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — the detection source is unsettled (hook payload vs terminal output, per agent), plus several packages
**Snapshot mode:** full
**Streak:** `#queue-truth` n8/12 — branch `feature/queue-truth/usage-limit`
**Implementer sizing:** [G] Sonnet · xhigh · [W] Opus · medium

## Affected Packages

- `tddy-session-activity-rules`
- `tddy-tools`
- `tddy-work-queue`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-usage-limit.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-usage-limit.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-usage-limit-initial-discovery.md`](2027-01-01-queue-truth-usage-limit-initial-discovery.md)

## Summary

On 2027-01-01 a worker sat stopped by a usage limit for three hours and nothing said so. This node detects the stop for Claude Code sessions, reports it as a new activity status `UsageLimited` (with the reset time when the agent gives one), and maps it onto the item's `session.lifecycle` as *stopped by a usage limit — resets HH:MM* (danger), which wakes the queue owner through n1's door.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- No usage-limit detection anywhere in `packages/*/src` (only a prompt mention, `tddy-agent-launch/src/project_home_prompt.md:150`).
- A usage-limited Claude Code turn ends like any other: `Done`/idle.

**State B:**

- **Detection source (decided):** Claude Code's `StopFailure` hook event — a turn that ended on an API error — which the installed CLI (2.1.352) has and tddy does not install yet. tddy's Claude hooks adapter installs it (`tddy-agent-backend/hooks/src/claude_hooks.rs`); `tddy-tools session-hook` reports it; a pure rule in `tddy-session-activity/rules` (`usage_limit.rs`) classifies its error as a usage limit and reads the reset time from the error text when present.
- Status `UsageLimited { resets_at? }` on the bus; n1's lifecycle mapping gains it.

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and code issues this change runs into.

### ℹ ANSWERED — usage context entries (`2026-11-11-*-usage-*`) — e.g. [`2026-11-11-acp-usage-update-cost-unbound.md`](../todo/2026-11-11-acp-usage-update-cost-unbound.md)

Those are token/cost accounting, not a stop; unrelated.

## Scope

- [ ] Detection rule + hook mapping.
- [ ] Status vocabulary.
- [ ] Lifecycle mapping on the item.
- [ ] Docs.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-session-activity/rules/src/usage_limit.rs` | new — classify a stop as usage-limited; read its reset time and instant | none (rules crate) |
| `packages/tddy-session-activity/rules/src/hook_status.rs` | edit — status `UsageLimited` | none |
| `packages/tddy-agent-backend/hooks/src/claude_hooks.rs` | edit — install `StopFailure` | none (flat-deps confirmed 2027-01-01; P90 nearby, low rebase risk) |
| `packages/tddy-session-activity/api/hook_request.rs` | edit — `StopFailure` → `UsageLimited` (the mapping `tddy-tools session-hook` and the target follower share; not `tddy-tools/src/session_hook/`, so row 2 (P373/P380) is not touched); `usage_limit_reset`, `usage_limit_notification_text` | none |
| `packages/tddy-session-activity/src/{session_notifications.rs, service/hook_reports.rs}` | edit — `session_notifications.rs`: one match arm only; `hook_reports.rs`: the status notification carries the reset time | P303 item 1 moves the activity service (`hook_reports.rs`) and item 5 names `session_notifications.rs` (re-exports): rebase risk only, decided with the orchestrator 2027-01-02 |
| `packages/tddy-session-lifecycle/src/queue_state_sync/lifecycle_of.rs` | edit — read the status as a lifecycle | P303 is the lifecycle → `tddy-session-activity` edge; this file takes none (it uses the `-rules` crate, a dependency since before) |
| `packages/tddy-session-agents/src/{session_agent_status.rs, session_agent_inference.rs}` | edit — exhaustive matches | none |
| `packages/tddy-work-queue/rules/src/item_signals.rs` | edit — `SessionLifecycle::UsageLimited`, `lifecycle_signals`, `usage_limit.resets_at` | none |
| `packages/tddy-work-queue/src/state_sync/{lifecycle.rs, routed_lifecycle.rs}` | edit — write `lifecycle_signals` | none |
| `packages/tddy-work-queue/tests/state_sync_acceptance.rs` | edit — new cases (n1's file) | none |
| `packages/tddy-tools/tests/session_hook_usage_limit_acceptance.rs` | new — the hook reports `UsageLimited` | none |
| `docs/dev/todo/2027-01-02-usage-limit-detection-for-codex-cursor-muse-and-target-zones.md` | new — the TODO the Boundaries name | none |

## Responsibility

- Owns usage-limit detection and the `UsageLimited` status.
- Owns its `session.lifecycle` mapping.

## Boundaries

- Claude Code only; Codex/Cursor detection recorded as TODO.
- Does not resume the session when the limit resets (future enhancement).
- Does not route cross-host (n4 carries it).

## Placement

**Streak:** `#queue-truth` — n8 of 12
**Unit:** stack `state-sync` — position 6 of 10 (n1 · n4 · n5 · n6 · n7 · **n8** · n9 · n10 · n11 · n12)
**Base:** `feature/queue-truth/pr-state` (n7)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1: the mapping extends n1's subscriber and its test drives n1's door.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | lifecycle subscriber and `session.lifecycle` key | adds one mapping arm | change other arms or the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_session_activity_rules::usage_limit::{classify_stop, StopFailureKind, STOP_FAILURE_EVENT}` and `SessionLifecycle::UsageLimited { resets_at }` in `tddy_work_queue_rules::item_signals` — bodies `TODO(usage-limit)`; the failing Rust tests. The `SessionActivityStatus::UsageLimited` bus status, the `StopFailure` install, the `session-hook` transport and its acceptance test are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green
**Concurrent with:** n4, n5, n6, n7, n9, n10 (wave 2)
**Blocks:** none
**Flat-deps gate:** row 2 (P373/P380) for `session_hook/transport.rs`. Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_claude_stop_for_a_usage_limit_is_classified_with_its_reset_time`** — `packages/tddy-session-activity/rules/tests/usage_limit_unit.rs`
  Recorded stop payload/message fixtures → `UsageLimited { resets_at }`; an ordinary stop is not.
- **`a_usage_limit_without_a_reset_time_is_still_a_usage_limit`** — `packages/tddy-session-activity/rules/tests/usage_limit_unit.rs`
  `resets_at: None`.
- **`another_api_error_is_not_a_usage_limit`** — `packages/tddy-session-activity/rules/tests/usage_limit_unit.rs`
  `Other { reason }`.
- **`an_ordinary_stop_is_not_a_failure`** — `packages/tddy-session-activity/rules/tests/usage_limit_unit.rs`
  `Stop` → `None`.
- **`a_usage_limited_session_marks_its_item_and_wakes_the_owner`** — `packages/tddy-work-queue/tests/state_sync_acceptance.rs`
  Lifecycle → danger signal with reset time, attention activity.
- **`the_session_hook_reports_usage_limited`** — `packages/tddy-tools/tests/session_hook_usage_limit_acceptance.rs`
  A stop hook event carrying the limit reaches the daemon as `UsageLimited`.

## Green steps

1. Rebase onto n7's tip; n1 tests pass.
2. Settle the detection source from a real usage-limited transcript/hook payload (record the fixture's origin); implement `classify_stop`.
3. Hook path (after row 2 lands).
4. Lifecycle arm.
5. Docs.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The new bus status (`SessionActivityStatus::UsageLimited`) is green's, not the contract's.** Exhaustive matches over that enum sit in five other crates. A contract variant would have to edit all five, with no local compile to check them. The contract pins the classifier and the queue-side `SessionLifecycle::UsageLimited`, which is what the queue reads.
- **The `StopFailure` fixtures are marked FIXME.** They follow the documented fields (`error`, `error_message`). Green's first step records a real payload from the installed CLI (2.1.352) and replaces them before implementing the rule. No fallback: an unrecognised `StopFailure` is `Other`, never a guessed usage limit.
- **`state_sync_acceptance.rs` (state-sync's file) gains one case** rather than a new suite, because the case is the lifecycle mapping that file pins.
- **Detection source: the `StopFailure` hook** (operator asked to decide in pass 2, 2027-01-01). Evidence: the identifier is in the installed Claude Code 2.1.352 binary; tddy installs 9 Claude hook events today (`CLAUDE_HOOK_EVENTS`) and not this one. Alternatives: scan the transcript tail for the limit message (text-matching a UI string; breaks on rewording), scan the agent's final message at `Stop` (same), or poll an account usage endpoint (needs credentials tddy does not hold). No fallback between sources (AGENTS.md: no fallbacks without consent): a session whose agent has no `StopFailure` (Cursor, Codex, Muse) gets no usage-limit signal — TODO per agent. Green captures the payload's exact shape from the CLI's hook schema into the fixture before writing the classifier.
- **The reset instant is a structured signal, `usage_limit.resets_at` (orchestrator, 2027-01-02).** The queue view and readiness read the item, not notification text, so `lifecycle_signals` writes the instant (epoch ms, decimal text, `info`) beside `session.lifecycle` and clears it under every other lifecycle. It is worked out from the agent's own time (`15:00`, `3pm`) as the next such time after the record's timestamp on the session host's clock; a time with a parenthesised zone, no time, or an unreadable clock records **no** instant — never a guess. Alternatives: a field on `SessionNotification` (66 struct literals in 54 files, unverifiable without a local build), parsing the operator text in the queue (the queue may be on another host). Consequences: a target session's time is read on the daemon's clock (TODO per target zone); nothing clears the signal at the reset itself — the session stays stopped until its next turn.
- **P303 overlap (orchestrator, 2027-01-02): accepted, rebase risk only.** The node edits two files P303 (`tddy-session-lifecycle` → `tddy-session-activity`) will move or re-export — one match arm in `session_notifications.rs`, and the status handler in `service/hook_reports.rs` — and adds no edge: `lifecycle_of.rs` uses `tddy-session-activity-rules`, a dependency already. The new helpers live in `tddy-session-activity/api/hook_request.rs`, so `session_notifications.rs` changes by the arm alone.
- **The idle crossing of a usage-limited status is not a lifecycle** (`lifecycle_of`): `BecameIdle` would record the session idle over the limit. Any later `Running` clears both signals.
- **`Other` `StopFailure`s report nothing**, as before the hook was installed: no guessed status for an API error that is not a limit.
- **Fixtures are not recorded payloads.** A usage-limited turn cannot be provoked on the build host. The classifier reads the field names and limit phrases found in the installed CLI (2.1.352: `error_details`, `last_assistant_message`, *You've hit your (usage) limit*, *(not your usage limit)* for server throttling); the fixtures stay marked FIXME until one is recorded.
- **`activity.proto`'s status-list comment is left as it is** (it names six statuses; the wire string is free text on the request): editing it regenerates two TypeScript packages, and the generator's tools could not be installed on the build host. The vocabulary is documented in `session-notifications.md`.
- Claude Code first; other agents TODO.
- Risk: row 2 (P373/P380, `tddy-tools/src/session_hook`) — a `needs` gate.
- Risk (low): flat-deps P90 (`tddy-core` → `tddy-agent-backend`) lies outside the current cut order and edits `tddy-core`'s imports of the backend, not `hooks/src/claude_hooks.rs`; at most a rebase. Flat-deps confirmed (2027-01-01) that no row names the hooks crate or the session-activity rules crate as its source, so no new gate.
- Risk (low, late): flat-deps P303 moves the freeze-watchdog types into `tddy-session-activity/rules`. This node adds other files there (`usage_limit.rs`, the `hook_status.rs` vocabulary), but both edit the rules crate's `lib.rs` and possibly its `BUILD.bazel` — a rebase conflict at most, no gate (flat-deps, 2027-01-01).

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-usage-limit-initial-discovery.md`)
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
