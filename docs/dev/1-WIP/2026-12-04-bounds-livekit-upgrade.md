# Changeset: the daemon runs livekit 0.12.2, so a failed join no longer leaks its session

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — dependency migration across many crates (every LiveKit consumer), breaking API changes 0.8–0.12, native webrtc-sys version change, behaviour gate is the LiveKit compat suite
**Streak**: `#bounds` 2/14 — `feature/bounds/livekit-upgrade`

## Initial Discovery

[2026-12-04-bounds-livekit-upgrade-initial-discovery.md](./2026-12-04-bounds-livekit-upgrade-initial-discovery.md) — Exploration 4 (LiveKit send path, SDK internals, PR #899) is the State A source; the upstream research is in Exploration 5 below.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-13-livekit-failed-join-leaks-its-session.md](../todo/2026-11-13-livekit-failed-join-leaks-its-session.md) | **⚠ DURING → narrowed here.** 0.12.2 contains livekit/rust-sdks #1745 (session/signalling of a failed or cancelled join closed). The upgrade closes the failed-join half; the entry is narrowed (not deleted) to what stays upstream: the `pending_requests` oneshot left per timed-out signal request and the unbounded signal queue while reconnecting — unless green finds 0.12.2 fixes them too (then ✅). Also fix the entry's stale test path (`tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs`). |
| [2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md](../todo/2026-11-05-tests-use-cheap-rpc-livekit-only-for-compatibility.md) | **ℹ Reference.** The compat package is exactly this node's behaviour gate; no LiveKit test is added outside it. |
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`, `oversized-file-livekit-peer-discovery.md` | **⚠ DURING.** Compile fixes only; no growth beyond what an API change forces. Shared-file conflicts with standalone n3, n4, n5 (whichever merges second rebases). |
| `packages/tddy-livekit/docs/code-issues/complexity-participant-run.md` | **⚠ DURING.** Same rule. |

## Affected Packages

- **Root `Cargo.toml` / every `Cargo.toml` naming `livekit = "0.7"` or `livekit-api = "0.5"`**: tddy-livekit, tddy-daemon-livekit, tddy-daemon, tddy-coder-cli, and the screen-sharing / VNC / testkit crates (complete list fixed in pass 2 with `grep -l 'livekit' packages/*/Cargo.toml`)
- **tddy-livekit**: compile fixes (events, errors, data-stream options)
- **tddy-daemon-livekit**: compile fixes
- **tddy-livekit-compat-tests**: `tests/webrtc_runtime_bounded.rs` gains the task assertion
- `Cargo.lock`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-livekit-upgrade.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-livekit-upgrade.md)
- [docs/ft/daemon/livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md)
- https://github.com/livekit/rust-sdks/pull/1745 ; https://github.com/livekit/rust-sdks/blob/main/livekit/CHANGELOG.md

## Summary

Move the workspace from `livekit 0.7.47` / `livekit-api 0.5.2` to `livekit 0.12.2` and its matching
`livekit-api`, `livekit-protocol` and (if consumed directly) `livekit-signaling`, fixing every compile
break in place. 0.12.2 closes the session of a failed or cancelled join (upstream #1745); 0.11/0.12 also
fix participant/track leaks on room close. The runtime pin from #899 stays. The bounded-runtime repro
also asserts that failed joins leave no tokio tasks behind.

## Background

Reconnect attempts rose from <60/h to ~300/h on 2026-12-04 while Desktop's memory grew. On 0.7.47 each
failed join leaves an `RtcSession` and four tasks for the life of the process (TODO 2026-11-13). The fix
exists only on the 0.12 line (0.7.53 is the newest 0.7, without it). Operator (2026-12-04): upgrade as a
node of this streak's stack, below the LiveKit backlog fixes (n11, n12, n14), so those are written against
0.12 once.

## Responsibility

- The version requirements of `livekit`, `livekit-api`, `livekit-protocol`, `livekit-signaling` across the workspace, and `Cargo.lock`.
- Every compile fix those versions force, in every crate.
- `failed_joins_leave_no_session_tasks_behind` in `tddy-livekit-compat-tests`.

## Boundaries

- No behaviour change: publisher, outbox, reassembly, counters are n11, n12, n14.
- No new LiveKit test outside `tddy-livekit-compat-tests`.
- Does not remove `pin_webrtc_runtime()`.

## Placement

**Streak:** `#bounds` — n2 of 14
**Unit:** stack `limits` — position 2 of 9 (n1 · **n2** · n8 · n9 · n10 · n11 · n12 · n13 · n14)
**Base:** `feature/bounds/limits` (n1)
**Why stacked:** n11, n12 and n14 are written against the 0.12 API. It needs nothing of n1 — it sits above n1 only because the stack is a line and n1 has more dependents (7 vs 3); cost: it cannot merge before n1.

## Dependencies

None of n1's surface or behaviour is consumed. (Placed above n1 for line order only.)

## Draft PR contract

An upgrade owns no new API. The first push of this PR is the failing repro assertion
`failed_joins_leave_no_session_tasks_behind` on the current 0.7.47 tree (it fails because 0.7.47 leaks
four tasks per failed join). The version bump and compile fixes are green's work: a bump in the contract
commit would break the build the successors are cut on.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — its test drives the SDK directly against the testkit server.
**Concurrent with:** n1, n3, n4, n5, n6, n7
**Blocks:** n11, n12, n14 (they compile against 0.12 types).

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [x] Versions bumped workspace-wide; workspace builds (`cargo check --workspace --all-targets`)
- [x] LiveKit compat suite green (`./test -p tddy-livekit-compat-tests`) — 76 passed, 0 failed (2026-12-05)
- [x] Repro asserts no leaked tasks — `failed_joins_leave_no_session_tasks_behind` passes on 0.7.47 (regression guard; see TODO measured section) and on 0.12.2
- [x] TODO 2026-11-13 narrowed (or resolved) with the verified upstream state

## Technical Changes

### State A

- `livekit = "0.7"` (resolved 0.7.47, `Cargo.lock:6582`) in tddy-coder-cli, tddy-daemon (×2), tddy-daemon-livekit; `livekit-api = "0.5"` (0.5.2) in tddy-daemon-livekit; more consumers through tddy-livekit.
- SDK 0.7.47: `EngineInner::connect` drops a failed `RtcSession` without `close()`; `full_reconnect` likewise (TODO 2026-11-13).
- `pin_webrtc_runtime()` (`tddy-livekit/src/webrtc_runtime.rs`, #899) called before every `Room::connect`.
- `tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs`: relay-only ICE, no TURN → every join fails at `wait_pc_connection`; asserts threads/fds bounded (Linux `/proc`, macOS `ps -M` / `/dev/fd`).

### State B

- Workspace on livekit 0.12.2; a failed join leaves no session tasks.
- The repro asserts tokio `num_alive_tasks()` returns to its baseline after N failed joins.

### Delta

- Cargo manifests + lock.
- Per-crate compile fixes (catalogue them in this changeset as they are made, so reviewers can check each against the CHANGELOG's breaking-changes entries for 0.8.0, 0.9.0, 0.10.0, 0.11.0, 0.12.0).
- `webrtc_runtime_bounded.rs`: new test.

Catalogue as made (2026-12-05):

- Manifests: `livekit "0.7" → "0.12"` in tddy-livekit, tddy-daemon-livekit, tddy-daemon (×2), tddy-coder-cli, tddy-daemon-rpc, tddy-session-lifecycle, tddy-e2e (optional), tddy-livekit-compat-tests, tddy-livekit-screen-capture, tddy-screenshare. Lock resolves livekit 0.12.2, webrtc-sys 0.3.55.
- `livekit-api` stays on its `0.5` line (0.5.2; the matching server-API line for the 0.12 SDK — 0.5.6 was tried and rejects: it resolves a `livekit-protocol` whose added fields break its own generated structs). Its `livekit-protocol` 0.7 line is held at 0.7.8 in the lock for the same reason (0.7.13 added fields `livekit-api` 0.5.2 does not initialise).
- `livekit-protocol` direct pin in tddy-livekit stays `"0.7"`: its only use (`room_roster.rs`) names the server-API type, which is the 0.7-line type. The SDK's own protocol (0.10.0) arrives transitively and is never named by tddy code.
- Source compile fixes: none. Every crate compiled unchanged against 0.12.2 (`cargo check --all-targets` clean) — tddy's surface (Room, events, data publish, RPC) is source-compatible across 0.8–0.12.
- Native: webrtc-sys 0.3.55 needs libwebrtc tag `webrtc-a545de4` (was `webrtc-51ef663`); CI downloads it, a local checkout needs its per-machine `LK_CUSTOM_WEBRTC` repointed.

## Implementation Milestones

- [ ] Bump + `cargo check --workspace --all-targets` clean
- [ ] Clippy clean on every LiveKit crate
- [ ] Compat suite green
- [ ] Repro green

## Testing Plan

The compat package (`tddy-livekit-compat-tests`, its own CI check "Rust LiveKit e2e tests") is the gate:
it proves the adapters behave the same on 0.12. The repro needs the testkit's LiveKit server (container),
as today. Every other crate's suite must still pass — their LiveKit-free tests catch type-level drift.

## Acceptance Tests

**tddy-livekit-compat-tests** — `packages/tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs`
- `failed_joins_leave_no_session_tasks_behind` — ten joins that fail at ICE; afterwards `Handle::current().metrics().num_alive_tasks()` is at its pre-join baseline (after a settle wait).
- (existing) the thread/descriptor-bounded assertions still pass.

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

- **0.12.2, not 0.7.53** — 0.7.53 lacks #1745 (research 2026-12-04, crates.io + CHANGELOG).
- **Stack position 2** (operator, 2026-12-04): so n11/n12/n14 are written against 0.12 once.
- **The contract commit is a failing test only** — an upgrade has no API of its own to publish.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-livekit-upgrade-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-livekit`, `./test -p tddy-daemon-livekit`, `./test -p tddy-livekit-compat-tests`, `./test -p tddy-daemon`, `./test -p tddy-coder-cli`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-livekit -- -D warnings`, `cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo clippy -p tddy-livekit-compat-tests -- -D warnings`, `cargo clippy -p tddy-daemon -- -D warnings`, `cargo clippy -p tddy-coder-cli -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
