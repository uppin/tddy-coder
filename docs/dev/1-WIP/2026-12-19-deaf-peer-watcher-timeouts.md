# Changeset: Forward timeouts reach the codebase-connection watcher

**Date**: 2026-12-19
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — three crates (tddy-daemon-extensions, tddy-daemon-kernel, tddy-daemon-livekit) and a port (trait) contract change; tests stay in memory
**Snapshot mode:** full

## Initial Discovery

See [`2026-12-19-deaf-peer-watcher-timeouts-initial-discovery.md`](./2026-12-19-deaf-peer-watcher-timeouts-initial-discovery.md).

## Prerequisites

- [2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md](../todo/2026-10-24-peer-forwarding-tests-use-livekit-below-the-binary-boundary.md) — **during**: the forwarder test drives `on_deadline_elapsed` directly with an empty room slot; no LiveKit.

## Related documentation

- PRD: [`docs/ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-watcher-timeouts.md`](../../ft/daemon/1-WIP/PRD-2026-12-19-deaf-peer-watcher-timeouts.md)

## Responsibility

- `tddy-daemon-extensions`: `PeerForwarder::on_deadline_elapsed(&self, peer_id: &str, status: &Status)` with a default no-op.
- `tddy-daemon-kernel`: `CommonRoom::forward_to_peer_within` and `open_relayed_stream` call it when their deadline fires, with the same status they return.
- `tddy-daemon-livekit`: `LiveKitPeerForwarder` implements it through `report_outcome` (→ `CodebaseConnectionWatcher::on_unanswered`).

## Boundaries

- Does not change the deadline text (n3) — tests assert the code and the peer, not the wording.
- Does not report a **relay idle** timeout mid-stream (a peer that opened and then went quiet) — left as is; recorded as a TODO if green finds it cheap to cover.
- Does not touch the watcher's debounce or transitions.

## Placement

**Streak:** `#deaf-peer` — n4 of 5
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. Shares `tddy-daemon-kernel/src/peer_forwarding.rs` with n3 (different hunks): whichever merges second rebases.

## Dependencies

None — this node depends on no other node of the streak.

## Draft PR contract

The first push publishes `PeerForwarder::on_deadline_elapsed` (default no-op), the LiveKit impl
(body `TODO(watcher-timeouts)`), and the failing tests below.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — kernel tests use the scripted fake `PeerForwarder` on paused time; the forwarder test uses a real watcher and an empty room slot
**Concurrent with:** n1, n2, n3
**Blocks:** nothing

    n1 ⇒ n5      (n2, n3, n4: standalone)

## Scope

- [ ] Port hook with default no-op
- [ ] Common room reports elapsed unary calls and stream opens
- [ ] LiveKit forwarder records them as unanswered

## Technical changes

### State A

`tokio::time::timeout(deadline, forwarder.call_unary(..))` drops the forwarder future;
`report_outcome` runs only when the call returns.

### State B

On `Err(Elapsed)` the common room builds the deadline status, calls
`forwarder.on_deadline_elapsed(peer, &status)`, and returns the status.

### Delta

| Package | Change |
|---|---|
| tddy-daemon-extensions | `peer_forwarder.rs` default method |
| tddy-daemon-kernel | `peer_forwarding.rs` two call sites; `tests/common_room_forwarding.rs` |
| tddy-daemon-livekit | `livekit_peer_forwarder.rs` impl + unit test |

## Acceptance tests

| Test | File | Validates |
|---|---|---|
| `a_forward_the_peer_never_answers_is_reported_to_the_forwarder_as_elapsed` | `packages/tddy-daemon-kernel/tests/common_room_forwarding.rs` | unary |
| `a_stream_the_peer_never_opens_is_reported_to_the_forwarder_as_elapsed` | same | stream open |
| `an_answered_forward_reports_no_elapsed_deadline` | same | no false report |
| `a_forward_whose_deadline_elapsed_is_recorded_as_unanswered_by_the_codebase_watcher` | `packages/tddy-daemon-livekit/src/livekit_peer_forwarder.rs` (unit) | watcher transition |

## TODO

- [x] Record initial discovery (`2026-12-19-deaf-peer-watcher-timeouts-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap

## Decisions & trade-offs

- **Kernel tells the forwarder** (operator 2026-12-19) over moving the deadline into every forwarder or a drop guard (which would misread a caller's cancel as silence).

## Technical debt & production readiness

## Validation results
