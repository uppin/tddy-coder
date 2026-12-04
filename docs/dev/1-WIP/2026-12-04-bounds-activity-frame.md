# Changeset: large tool calls reach session-room mirrors, and the room stops re-reading the activity log

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate (tddy-daemon-livekit), a file-reading seam (incremental tail with truncation/replacement), broadcast size guarantee
**Streak**: `#bounds` 3/14 — `feature/bounds/activity-frame`

## Initial Discovery

[2026-12-04-bounds-activity-frame-initial-discovery.md](./2026-12-04-bounds-activity-frame-initial-discovery.md) — Exploration 3 § Gap 7 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-24-session-room-activity-broadcast-over-8k-dropped.md](../todo/2026-10-24-session-room-activity-broadcast-over-8k-dropped.md) | **✅ RESOLVED HERE.** The bounded frame is the entry's first proposal, without the fetch-by-`call_id` half — no broadcast consumer reads bodies, and the web pane already gets them over the chunked `StreamSessionActivity`. Its "a live Activity pane misses" claim is stale (Exploration 3 § Gap 7). Wrap deletes the file. |
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md` | **⚠ DURING.** The frame builder and tail reader are a new module `session_activity_feed.rs`; `session_room.rs` only swaps its two calls (net shrink expected). Shared-file conflict with n2, n4, n12. |
| `packages/tddy-daemon-livekit/docs/code-issues/complexity-session-room-run.md` | **⚠ DURING.** Not grown. |
| `TODO(session-room): read only what was appended since the last tick` (`session_room.rs:2548-2551`) | **✅ RESOLVED HERE** (in-code TODO, removed). |

## Affected Packages

- **tddy-daemon-livekit**: `src/session_activity_feed.rs` (new), `src/session_room.rs` (uses it)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-activity-frame.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-activity-frame.md)
- [docs/ft/daemon/session-room.md](../../ft/daemon/session-room.md)
- [docs/ft/daemon/session-worktree-sync.md](../../ft/daemon/session-worktree-sync.md)

## Summary

`ActivityFrame::of(&AgentActivityRecord)` builds the `session.activity` broadcast: every field but `input`
and `result`, plus their byte sizes; if the encoded frame would still exceed `MAX_BROADCAST_PAYLOAD_BYTES`,
`changed_paths` is trimmed and `changed_paths_truncated` set. `ActivityTail` reads `agent-activity.jsonl`
from the offset it last reached, re-reading from 0 if the file shrank or was replaced. The session room's
poll uses both.

## Background

624 records refused as too large on 2026-12-04; consumers (`tddy-session-sync`, `tddy-session-agents`) read
only `activity_seq` / `call_id` / `status`; a drop makes the next delta mismatch `prev_seq` → `SequenceGap`
→ full reconcile from the WIP ref. The room also re-reads the whole file every 2 s.

## Responsibility

- `tddy_daemon_livekit::session_activity_feed::{ActivityFrame, ActivityTail}`.
- The frame's wire shape: the existing `AgentActivity` proto with `input`/`result` empty plus the two size fields and the truncation flag — **if** the proto lacks them, adding three optional fields to `AgentActivity` in `tddy-service` (decided in pass 2 from the proto; recorded here).

## Boundaries

- No change to `agent-activity.jsonl`, `StreamSessionActivity`, or the 8 KiB limit.
- No fetch-by-`call_id` RPC (nothing needs it).

## Placement

**Streak:** `#bounds` — n3 of 14
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it.

## Dependencies

None — standalone. Nothing in this PR is another node's surface.

## Draft PR contract

First push: `ActivityFrame` and `ActivityTail` with `// TODO(activity-frame): implement` bodies (frame
returns the record unchanged; tail reads the whole file), and the failing tests.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — its tests build records and files of their own.
**Concurrent with:** n1, n2, n4, n5, n6, n7
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Frame builder with size guarantee
- [ ] Incremental tail reader
- [ ] Session room uses both; in-code TODO removed

## Technical Changes

### State A

- `session_room.rs:2581-2629` broadcasts each new row; `:2622` marks before publish; `:2624-2628` warn on failure; topic `:1465`.
- `tddy-service/src/lib.rs:429-446` `agent_activity_to_proto` copies full bodies.
- `tddy-livekit/src/broadcast.rs:22` 8 KiB, `:108-114` refuse-never-chunk.
- `session_room.rs:2548-2551` whole-file re-read every `poll_interval_ms` (2000).

### State B

- Broadcast frames are bodies-free and ≤ 8 KiB by construction; reads are incremental.

### Delta

- New module + tests `tests/session_activity_frame_acceptance.rs`; `session_room.rs` swaps calls.

## Implementation Milestones

- [ ] `ActivityFrame` + tests
- [ ] `ActivityTail` + tests
- [ ] Adoption in the poll

## Testing Plan

Integration tests over temp files and synthetic records; one mirror-level test feeding frames into
`tddy-session-sync`'s delta decision (dev-dependency already present? confirm in pass 2; else assert on
`activity_seq` continuity of the produced frames).

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/session_activity_frame_acceptance.rs`
- `a_record_with_a_twenty_kib_result_is_framed_under_the_broadcast_limit_with_its_result_size`
- `a_record_whose_changed_paths_exceed_the_limit_is_framed_with_a_trimmed_list_and_the_truncation_flag`
- `consecutive_frames_including_a_large_call_have_no_sequence_gap`
- `a_tail_after_n_appended_rows_reads_only_those_rows`
- `a_tail_over_a_truncated_or_replaced_file_reads_it_again_from_the_start`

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

- **Strip, don't chunk** — `broadcast.rs` refuses chunking on purpose; no consumer needs bodies.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-activity-frame-initial-discovery.md`)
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
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-livekit`) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
