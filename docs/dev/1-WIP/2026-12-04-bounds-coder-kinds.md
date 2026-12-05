# Changeset: a stopped Coder workspace is named as stopped, and followers stop hammering it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — three crates (tddy-remote-shell, tddy-agent-launch, tddy-cli-sessions), retry timing semantics tested with paused time and scripted shells
**Streak**: `#bounds` 9/13 — `feature/bounds/coder-kinds`
**PR**: #1141 — https://github.com/uppin/tddy-coder/pull/1141
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-coder-kinds-initial-discovery.md](./2026-12-04-bounds-coder-kinds-initial-discovery.md) — Exploration 1 § Gap 3 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-remote-shell/docs/code-issues/oversized-file-coder.md` | **⚠ DURING.** Classification goes in a new module `src/coder/unreachable.rs`; `coder.rs` only calls it (net growth ≤ a few lines). |
| [2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md](../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md) | **⚠ DURING — recorded, not fixed here.** A hanging `coder ssh` still ends as `TimedOut`; the connect deadline stays that entry's. The new kinds apply only when the CLI exits with its words. |
| [2026-11-22-coder-target-resume-shows-no-progress.md](../todo/2026-11-22-coder-target-resume-shows-no-progress.md), [2026-11-16-coder-hosts-never-run-against-a-real-deployment.md](../todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md) | **— Unrelated.** |
| `#host-roster` (#1122 Coder lifecycle, #1123 roster) | **Out of this streak (operator, 2026-12-04).** The shared per-workspace breaker and closing it from the workspace's state wait for those PRs. Recorded by this node as a new TODO, `docs/dev/todo/2026-12-04-coder-breaker-follows-host-roster-state.md` (*Category:* Future enhancement; *released by:* #1122 + #1123 merging). |

## Affected Packages

- **tddy-remote-shell**: `src/error.rs` (`Unreachable { kind, detail }`), `src/coder/unreachable.rs` (new), `src/coder.rs` (`output_of` classifies)
- **tddy-agent-launch**: `src/log_follower.rs` (`follow_polling` backoff, `follow` park on terminal kinds, `file_size` stops swallowing)
- **tddy-cli-sessions**: `src/tmux_location.rs` (`WatchBackoff` jumps to cap on a terminal kind), `src/cli_session_manager/tmux_reattach.rs` (log once per kind)
- `docs/dev/todo/2026-12-04-coder-breaker-follows-host-roster-state.md` (new)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-coder-kinds.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-coder-kinds.md)
- [docs/ft/daemon/session-liveness.md](../../ft/daemon/session-liveness.md)
- [docs/ft/daemon/claude-cli-session.md](../../ft/daemon/claude-cli-session.md)

## Summary

`RemoteShellError::Unreachable` carries an `UnreachableKind` — `WorkspaceStopped`, `AuthExpired`,
`VersionMismatch` or `Transport` — classified from the `coder` CLI's words; the first three are terminal.
The transcript follower backs off (500 ms doubling to 30 s, then to the 10-min park cap on a terminal kind)
instead of polling every 500 ms; the hook-log follower and the detach watcher jump to their cap on a
terminal kind. Each logs the kind once per transition. Parked followers/watchers read on the limit
`coder.parked_followers`.

## Background

10.4k `coder ssh` failures in 51 h of Desktop log against stopped / expired / mismatched workspaces,
each a fresh process. `follow_polling` (`log_follower.rs:362-404`) polls every 500 ms with no backoff,
and `file_size` (`:408-420`) swallows the error, so the storm is silent. Operator (2026-12-04): the
shared breaker + reset wait for `#host-roster`; classification and paced callers proceed now.

## Responsibility

- `tddy_remote_shell::{UnreachableKind (+ is_terminal, as_str), classify_coder_failure}` and the `kind` field of `RemoteShellError::Unreachable` (every construction site; `CoderShell::output_of` classifies).
- `tddy_agent_launch::follow_pacing::{FollowPacing (polling, streaming, with_limits, after), FollowOutcome, PacingStep, PARK_CAP, PARKED_FOLLOWERS_LIMIT}` and `follow` / `follow_polling` driven by it (`file_size` stops swallowing the error).
- `WatchBackoff::on_terminal_unreachable` (`tddy-cli-sessions`), and the kind carried through `TmuxUnreachable` to `watch_until_gone`.
- Limit `coder.parked_followers` (`Breaker`; depth = followers currently parked).
- `docs/dev/todo/2026-12-04-coder-breaker-follows-host-roster-state.md`.

## Boundaries

- No per-workspace shared breaker, no shared probe, no reset on start (TODO, waits for `#host-roster`).
- No connect deadline (TODO 2026-11-30).
- `SshShell` gets `Transport` for every failure (its CLI words are not classified here).

## Placement

**Streak:** `#bounds` — n9 of 13
**Unit:** stack `limits` — position 4 of 8 (n1 · n7 · n8 · **n9** · n10 · n11 · n12 · n13)
**Base:** `feature/bounds/rpc-release` (n8)
**Why stacked:** uses n1's `Backoff` and registers a limit. Above n7/n8 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` (#1131) limits | `tddy_limits::Backoff`, `LimitRegistry`, `LimitHandle` | follower pacing uses `Backoff`; parked count is a limit | write its own backoff type or change `Backoff`'s API |

## Draft PR contract

First push: `UnreachableKind`, the `kind` field (every existing construction site passes `Transport`),
`classify_coder_failure` returning `Transport` (`// TODO(coder-kinds): implement`), the pacing hooks'
signatures, the TODO file, and the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (the pacing tests drive `Backoff`).
**Concurrent with:** n7, n8, n10, n11
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

## Scope

- [x] Classification + kinds
- [x] Transcript follower backoff, hook follower park
- [x] Detach watcher jump-to-cap
- [x] Limit + once-per-transition logging
- [x] TODO for the breaker

## Technical Changes

### State A

- `error.rs:11-29` `Unreachable { detail }` / `TimedOut` / `Exited` / `Spawn`; `coder.rs:378-386` builds `Unreachable` from stderr/stdout; unit test `coder.rs:621-641` uses "workspace must be started".
- `log_follower.rs:304-357` `follow` (`REOPEN_BACKOFF` 200 ms → 30 s, reset on a line); `:362-404` `follow_polling` fixed 500 ms; `:408-420` `file_size` `.ok()?`.
- `tddy-cli-sessions/src/tmux_location.rs:208-260` `WatchBackoff` (10 s → 300 s); `tmux_reattach.rs:148-217` warns every failure (`:194-198`).

### State B

- `Unreachable { kind, detail }`; classification matches the CLI's "must be started" / "stopped", "session … expired" / "sign in", "version mismatch" phrases; else `Transport`.
- `follow_polling`: on error, delays follow `Backoff(500 ms, 30 s)`; on a terminal kind, the park cap (10 min); resets on success.
- `follow`: on a terminal kind, delay jumps to the park cap.
- `WatchBackoff`: on a terminal kind, jumps to `DETACH_WATCH_MAX_INTERVAL`.
- One `info` line per kind transition per follower/watcher, naming the target and kind.

### Delta

- tddy-remote-shell: `src/coder/unreachable.rs` + tests; `error.rs`; `coder.rs` call.
- tddy-agent-launch: `log_follower.rs` pacing + `tests/transcript_follower_acceptance.rs` and `tests/remote_hook_follower_acceptance.rs` additions.
- tddy-cli-sessions: `tmux_location.rs` + `src/tmux_location_tests.rs` additions.

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(coder-kinds)` bodies; do not
rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`.

1. **Classify** — `packages/tddy-remote-shell/src/coder/unreachable.rs`. Lower-case the CLI output and
   match substrings: `"must be started"` or `"is stopped"` → `WorkspaceStopped`; `"session has expired"`,
   `"signed out"`, `"coder login"` → `AuthExpired`; `"version mismatch"` → `VersionMismatch`; else
   `Transport`. `is_terminal` → `!matches!(self, Transport)`. (`CoderShell::output_of` already calls the
   classifier.) → `./dev cargo test -p tddy-remote-shell`
2. **`FollowPacing::after`** — `packages/tddy-agent-launch/src/follow_pacing.rs`. Keep a
   `tddy_limits::Backoff::new(base * 2, max)` (n1's type) and an `Option<UnreachableKind>` "parked on"
   plus an `Option<tddy_limits::InFlight>` guard. `Delivered`/`Quiet` → reset the backoff, drop the guard,
   delay = `base`; log one line ("… answers again") only when leaving a parked state.
   `Unreachable(Transport)` → delay = `backoff.next_delay()` (no log). `Unreachable(kind)` with
   `kind.is_terminal()` → delay = `PARK_CAP`; on entering this kind (different from the stored one) take
   `self.limit.enter()` and return `log: Some(format!("… {}: waiting {PARK_CAP:?} between probes",
   kind.as_str()))`; otherwise `log: None`. → `./dev cargo test -p tddy-agent-launch --test
   follow_pacing_acceptance`
3. **Wire the followers** — `packages/tddy-agent-launch/src/log_follower.rs`.
   - `follow_polling`: make `file_size` return `Result<Option<u64>, RemoteShellError>` (stop `.ok()?`);
     map each poll to `FollowOutcome` (`Delivered` when bytes were delivered, `Quiet` when the size did
     not grow, `Unreachable(kind)` from `RemoteShellError::Unreachable { kind, .. }`, `Unreachable(
     Transport)` for any other error); sleep `pacing.after(outcome).delay`; `log::info!` the step's log.
     Replace `POLL_INTERVAL` with `FollowPacing::polling()`.
   - `follow`: replace the hand-rolled `REOPEN_BACKOFF` doubling with `FollowPacing::streaming()`: a
     stream that delivered → `Delivered`; an `exec_streamed` error → `Unreachable(kind)`; a stream that
     ended without delivering → `Quiet`… but keep today's doubling for that case by reporting
     `Unreachable(Transport)` (an ended-empty stream is what an unreachable target looks like there).
   → the follower suites `tests/transcript_follower_acceptance.rs`, `tests/remote_hook_follower_acceptance.rs`
4. **The watcher** — `packages/tddy-cli-sessions/src/tmux_location.rs`: `on_terminal_unreachable` adds
   `self.next` to `unreachable_for` (as `on_unreachable` does, so the grace still runs) and sets
   `self.next = self.cap`. Carry the kind to the watcher: change `pub struct TmuxUnreachable(pub String)`
   to `pub struct TmuxUnreachable { pub reason: String, pub terminal: bool }` with
   `TmuxUnreachable::new(reason)` (terminal false) and `::terminal(reason)`, update the 14 construction
   sites (`grep -rn "TmuxUnreachable(" packages`); in `tddy-agent-launch`'s `TargetTmux`
   (`remote_agent_launch/target_tmux_location.rs`) build `terminal` from `RemoteShellError::Unreachable {
   kind, .. }` with `kind.is_terminal()`; in `watch_until_gone`
   (`cli_session_manager/tmux_reattach.rs:148-217`) call `on_terminal_unreachable` for a terminal one and
   log the reason once per transition instead of on every probe.
5. **Gates** — `./test -p tddy-remote-shell -p tddy-agent-launch -p tddy-cli-sessions -p
   tddy-session-lifecycle`; clippy `--no-deps` on those four; `./dev cargo fmt`.

Do **not**: add a shared per-workspace breaker or a reset from workspace state (the TODO this node
writes, released by #host-roster #1122/#1123), or a connect deadline (TODO 2026-11-30).

## Implementation Milestones

- [x] Kinds + classifier
- [x] `follow_polling` backoff
- [x] Terminal-kind parking in `follow` and `WatchBackoff`
- [x] Limit + logging

## Testing Plan

Classifier: unit tests on CLI output strings. Followers: acceptance tests over a scripted `RemoteShell`
double that counts calls, with tokio paused time (`start_paused`). Watcher: unit tests on `WatchBackoff`.
No real `coder` binary.

## Acceptance Tests

Approved by the operator 2026-12-04.

**tddy-remote-shell** — `packages/tddy-remote-shell/src/coder/unreachable.rs` (unit)
- `a_workspace_that_must_be_started_is_classified_as_stopped` — ❌
- `an_expired_coder_session_is_classified_as_auth_expired` — ❌
- `a_client_server_version_mismatch_is_classified_as_version_mismatch` — ❌
- `an_unrecognised_failure_is_classified_as_transport` — ✅ guard
- `only_transport_is_not_terminal` — ❌
- (existing, now expecting `WorkspaceStopped`) `coder.rs` `an_unreachable_workspace_says_what_the_cli_printed_on_either_stream`; `tests/coder_shell_acceptance.rs` `a_stopped_workspace_is_unreachable_not_a_failed_command` — ❌

**tddy-agent-launch** — `packages/tddy-agent-launch/tests/follow_pacing_acceptance.rs`
- `a_transcript_follower_backs_off_while_its_target_is_unreachable` — ❌
- `a_transcript_follower_whose_workspace_is_stopped_waits_its_park_cap_between_probes` — ❌
- `a_follower_says_why_it_parked_once_per_transition` — ❌
- `a_follower_resumes_at_its_base_rate_when_the_target_answers` — ✅ guard
- `a_quiet_poll_keeps_the_base_rate` — ✅ guard
- `parked_followers_are_counted_on_the_parked_followers_limit` — ❌

**tddy-cli-sessions** — `packages/tddy-cli-sessions/src/tmux_location_tests.rs`
- `a_detach_watcher_jumps_to_its_cap_on_a_stopped_workspace` — ❌
- `a_transport_failure_keeps_doubling_as_before` — ✅ guard

Regression gates: `tddy-agent-launch/tests/{transcript_follower_acceptance,remote_hook_follower_acceptance}.rs`,
`tddy-cli-sessions` tmux reattach tests, `tddy-session-lifecycle/tests/remote_target_tmux_reconnect`.

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) the pacing is a pure state machine (`FollowPacing`) tested directly; the
  follower suites are the regression gate for its wiring; (2) the watcher takes the kind through
  `TmuxUnreachable` in green (14 mechanical sites), the contract adds `WatchBackoff::on_terminal_unreachable`;
  (3) base moved from n2 (dropped) to n8 (#1140). Two existing tests now expect `WorkspaceStopped`.

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

2026-12-05 — no gaps. Stack gate: base `feature/bounds/rpc-release` merged (7c1e47941, no
conflicts); `origin/<base>..HEAD` holds only this PR's commits. Every `## Responsibility` item is
implemented (`classify_coder_failure`, `is_terminal`, `FollowPacing::after`, both followers wired,
`WatchBackoff::on_terminal_unreachable`, the kind carried through `TmuxUnreachable` to
`watch_until_gone`, `coder.parked_followers`, once-per-transition logging); no `## Dependencies`
surface implemented here (`tddy_limits::Backoff` used as-is); `## Boundaries` held (no breaker, no
connect deadline, `SshShell` stays `Transport`). Scoped gates: `./test -p tddy-remote-shell -p
tddy-agent-launch -p tddy-cli-sessions` 847 passed / 0 failed; clippy `--no-deps --all-targets -D
warnings` clean on the three packages (the `tddy-session-activity` unused-import error on macOS is
pre-existing and that import is Linux-only — left alone); `cargo fmt --check` clean.

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **Breaker + reset out of the streak** (operator, 2026-12-04): they need the workspace's real state, which `#host-roster` delivers.
- **Park cap 10 min** for followers (the watcher keeps its existing 300 s cap): a stopped workspace usually stays stopped for hours; an operator start already re-attaches through the start path.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-coder-kinds-initial-discovery.md`)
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
- [x] Run the touched packages' tests (`./test -p tddy-remote-shell`, `./test -p tddy-agent-launch`, `./test -p tddy-cli-sessions`) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-remote-shell -- -D warnings`, `cargo clippy -p tddy-agent-launch -- -D warnings`, `cargo clippy -p tddy-cli-sessions -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
