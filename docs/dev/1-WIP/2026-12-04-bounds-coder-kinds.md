# Changeset: a stopped Coder workspace is named as stopped, and followers stop hammering it

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — three crates (tddy-remote-shell, tddy-agent-launch, tddy-cli-sessions), retry timing semantics tested with paused time and scripted shells
**Streak**: `#bounds` 10/14 — `feature/bounds/coder-kinds`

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

- `tddy_remote_shell::UnreachableKind` (+ `is_terminal()`), the `kind` field of `RemoteShellError::Unreachable`, `classify_coder_failure(&str) -> UnreachableKind`.
- The follower and watcher pacing rules (`follow_polling`, `follow`, `WatchBackoff::on_unreachable(kind)`), using `tddy_limits::Backoff`.
- Limit `coder.parked_followers` (`Breaker` kind; depth = parked count).
- The new TODO file.

## Boundaries

- No per-workspace shared breaker, no shared probe, no reset on start (TODO, waits for `#host-roster`).
- No connect deadline (TODO 2026-11-30).
- `SshShell` gets `Transport` for every failure (its CLI words are not classified here).

## Placement

**Streak:** `#bounds` — n10 of 14
**Unit:** stack `limits` — position 5 of 9 (n1 · n2 · n8 · n9 · **n10** · n11 · n12 · n13 · n14)
**Base:** `feature/bounds/rpc-release` (n9)
**Why stacked:** uses n1's `Backoff` and registers a limit. Above n2/n8/n9 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` limits | `tddy_limits::Backoff`, `LimitRegistry`, `LimitHandle` | follower pacing uses `Backoff`; parked count is a limit | write its own backoff type or change `Backoff`'s API |

## Draft PR contract

First push: `UnreachableKind`, the `kind` field (every existing construction site passes `Transport`),
`classify_coder_failure` returning `Transport` (`// TODO(coder-kinds): implement`), the pacing hooks'
signatures, the TODO file, and the failing tests. Builds clean.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green (the pacing tests drive `Backoff`).
**Concurrent with:** n8, n9, n11, n12
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Classification + kinds
- [ ] Transcript follower backoff, hook follower park
- [ ] Detach watcher jump-to-cap
- [ ] Limit + once-per-transition logging
- [ ] TODO for the breaker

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

## Implementation Milestones

- [ ] Kinds + classifier
- [ ] `follow_polling` backoff
- [ ] Terminal-kind parking in `follow` and `WatchBackoff`
- [ ] Limit + logging

## Testing Plan

Classifier: unit tests on CLI output strings. Followers: acceptance tests over a scripted `RemoteShell`
double that counts calls, with tokio paused time (`start_paused`). Watcher: unit tests on `WatchBackoff`.
No real `coder` binary.

## Acceptance Tests

**tddy-remote-shell** — `packages/tddy-remote-shell/src/coder/unreachable.rs` (unit)
- `a_workspace_that_must_be_started_is_classified_as_stopped`
- `an_expired_coder_session_is_classified_as_auth_expired`
- `a_client_server_version_mismatch_is_classified_as_version_mismatch`
- `an_unrecognised_failure_is_classified_as_transport`
- `only_transport_is_not_terminal`

**tddy-agent-launch** — `packages/tddy-agent-launch/tests/transcript_follower_acceptance.rs`
- `a_transcript_follower_backs_off_while_its_target_is_unreachable`
- `a_transcript_follower_whose_workspace_is_stopped_waits_its_park_cap_between_probes`
- `a_transcript_follower_resumes_and_resets_its_delay_when_the_target_answers`

**tddy-agent-launch** — `packages/tddy-agent-launch/tests/remote_hook_follower_acceptance.rs`
- `a_hook_follower_whose_workspace_is_stopped_parks_at_its_cap_and_logs_the_kind_once`
- `parked_followers_are_counted_on_the_parked_followers_limit`

**tddy-cli-sessions** — `packages/tddy-cli-sessions/src/tmux_location_tests.rs`
- `a_detach_watcher_jumps_to_its_cap_on_a_stopped_workspace`
- `a_transport_failure_keeps_doubling_as_before`

## Technical Debt & Production Readiness

_(populated during development)_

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

_(not run)_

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
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-remote-shell`, `./test -p tddy-agent-launch`, `./test -p tddy-cli-sessions`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-remote-shell -- -D warnings`, `cargo clippy -p tddy-agent-launch -- -D warnings`, `cargo clippy -p tddy-cli-sessions -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
