# Changeset: large tool calls reach session-room mirrors, and the room stops re-reading the activity log

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — two crates (tddy-daemon-livekit, tddy-fs: a new `Fs::read_from` port method + `MemFs::bytes_read`), a file-reading seam (incremental tail with partial rows and truncation), broadcast size guarantee
**Streak**: `#bounds` 2/13 — `feature/bounds/activity-frame`
**PR**: #1134 — https://github.com/uppin/tddy-coder/pull/1134
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-activity-frame-initial-discovery.md](./2026-12-04-bounds-activity-frame-initial-discovery.md) — Exploration 3 § Gap 7 is the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-10-24-session-room-activity-broadcast-over-8k-dropped.md](../todo/2026-10-24-session-room-activity-broadcast-over-8k-dropped.md) | **✅ RESOLVED HERE.** The bounded frame is the entry's first proposal, without the fetch-by-`call_id` half — no broadcast consumer reads bodies, and the web pane already gets them over the chunked `StreamSessionActivity`. Its "a live Activity pane misses" claim is stale (Exploration 3 § Gap 7). Wrap deletes the file. |
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md` | **⚠ DURING.** The frame builder and tail reader are a new module `session_activity_feed.rs`; `session_room.rs` only swaps its two calls (net shrink expected). Shared-file conflict with n3, n11. |
| `packages/tddy-daemon-livekit/docs/code-issues/complexity-session-room-run.md` | **⚠ DURING.** Not grown. |
| `TODO(session-room): read only what was appended since the last tick` (`session_room.rs:2548-2551`) | **✅ RESOLVED HERE** (in-code TODO, removed). |

## Affected Packages

- **tddy-daemon-livekit**: `src/session_activity_feed.rs` (new), `src/session_room.rs` (uses it)
- **tddy-fs**: [README.md](../../../packages/tddy-fs/) — `Fs::read_from` port method, `MemFs::bytes_read` test counter

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-activity-frame.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-activity-frame.md)
- [docs/ft/daemon/session-room.md](../../ft/daemon/session-room.md)
- [docs/ft/daemon/session-worktree-sync.md](../../ft/daemon/session-worktree-sync.md)

## Summary

`activity_frame(record, limit)` builds the `session.activity` broadcast: every field but `input` and
`result`; if the encoded frame would still exceed `limit` (`MAX_BROADCAST_PAYLOAD_BYTES`), `changed_paths`
is trimmed from the end until it fits. `ActivityTail` reads `agent-activity.jsonl` from the offset it last
reached (through the new `Fs::read_from`), leaves a half-written row for the next read, and re-reads from
0 if the file shrank. The session room's poll uses both.

## Background

624 records refused as too large on 2026-12-04; consumers (`tddy-session-sync`, `tddy-session-agents`) read
only `activity_seq` / `call_id` / `status`; a drop makes the next delta mismatch `prev_seq` → `SequenceGap`
→ full reconcile from the WIP ref. The room also re-reads the whole file every 2 s.

## Responsibility

- `tddy_daemon_livekit::session_activity_feed::{activity_frame, ActivityTail}` (`ActivityTail::{of_session, read_new}`).
- The frame's wire shape: the existing `activity.AgentActivityRecord` proto with `input` / `result` unset and `changed_paths` trimmed from the end to fit — **no proto change** (pass-2 revision: no consumer reads byte sizes or a truncation flag).
- `tddy_fs::Fs::read_from(path, offset)` (default method; `DiskFs` and `MemFs` overrides) and `tddy_fs::MemFs::bytes_read()`.
- The session room's poll using both (`session_room.rs` `read_activity_log` / `broadcast_new_activity`).

## Boundaries

- No change to `agent-activity.jsonl`, `StreamSessionActivity`, or the 8 KiB limit.
- No fetch-by-`call_id` RPC (nothing needs it).

## Placement

**Streak:** `#bounds` — n2 of 13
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
**Concurrent with:** n1, n3, n4, n5, n6
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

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

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `// TODO(activity-frame)` bodies; do
not rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`. The tests are in
`packages/tddy-daemon-livekit/tests/session_activity_frame_acceptance.rs`.

1. **`activity_frame`** — `packages/tddy-daemon-livekit/src/session_activity_feed.rs`. Convert with
   `tddy_service::agent_activity_to_proto(record)`, then set `input = None` and `result = None`. Encode
   with `prost::Message::encode_to_vec`. While `encoded.len() > limit` and `changed_paths` is not empty,
   drop paths from the **end** (remove half of the remaining paths per step, then single paths, so a
   2,000-path call costs a handful of encodes, not 2,000) and re-encode. Return the bytes.
2. **`MemFs::read_from` and `DiskFs::read_from`** — `packages/tddy-fs/src/mem.rs` and `src/disk.rs`.
   `MemFs`: look the file up like `read` does, slice from `offset`, and add only the **slice's** length to
   `bytes_read`. `DiskFs`: `File::open`, `seek(SeekFrom::Start(offset))`, `read_to_end`. Keep the trait's
   default method as the fallback for other adapters. Add a unit test per adapter in their existing test
   modules (offset 0, mid-file, past the end → empty).
3. **`ActivityTail::read_new`** — same file. Algorithm:
   - missing log → `Ok(vec![])`;
   - `len = fs.metadata(&self.log)?.len()` (check `FsMetadata`'s field name); if `len < self.offset`,
     set `self.offset = 0` (truncated);
   - `bytes = fs.read_from(&self.log, self.offset)?`; take everything up to and including the **last**
     `\n` as complete rows; advance `self.offset` by that many bytes; the rest stays for next time;
   - parse each non-empty line with `serde_json::from_str::<AgentActivityRecord>`, skip (with a `warn!`)
     malformed lines, and coalesce by `call_id` keeping first-seen order with the **latest row winning**.
     The log reader in `tddy-changeset` uses a private `superseded(earlier, later)` rule
     (`packages/tddy-changeset/src/agent_activity.rs:385`); make it `pub` and use it so the tail and the
     whole-file reader agree.
4. **Adopt it in the session room** — `packages/tddy-daemon-livekit/src/session_room.rs`.
   `read_activity_log` (≈ line 2556) reads the whole log each tick through `read_agent_activity`. Give the
   poll an `ActivityTail` field, and keep a coalesced `Vec<AgentActivityRecord>` of the session's calls
   (cap it at `tddy_core::agent_activity::AGENT_ACTIVITY_READ_CAP`, dropping the oldest), merging each
   tick's `read_new` result into it with the same `superseded` rule; pass that vector where the whole log
   was passed. Keep the blocking read on `spawn_blocking`. In `broadcast_new_activity` (≈ line 2581)
   replace `tddy_service::agent_activity_to_proto(record).encode_to_vec()` with
   `activity_frame(record, tddy_livekit::broadcast::MAX_BROADCAST_PAYLOAD_BYTES)`. Delete the
   `TODO(session-room): read only what was appended …` doc paragraph.
5. **Gates** — `./dev cargo test -p tddy-daemon-livekit --test session_activity_frame_acceptance`, then
   `./test -p tddy-daemon-livekit -p tddy-fs`, `./dev cargo clippy --no-deps -p tddy-daemon-livekit -p
   tddy-fs -p tddy-changeset --all-targets -- -D warnings`, `./dev cargo fmt`.

Do **not**: change the proto, `agent-activity.jsonl`'s format, `StreamSessionActivity`, or the 8 KiB limit;
chunk broadcasts; or grow `session_room.rs` beyond the swapped calls (it is over its file budget —
`packages/tddy-daemon-livekit/docs/code-issues/oversized-file-session-room.md`).

## Implementation Milestones

- [ ] `ActivityFrame` + tests
- [ ] `ActivityTail` + tests
- [ ] Adoption in the poll

## Testing Plan

Integration tests over temp files and synthetic records; one mirror-level test feeding frames into
`tddy-session-sync`'s delta decision (dev-dependency already present? confirm in pass 2; else assert on
`activity_seq` continuity of the produced frames).

## Acceptance Tests

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/tests/session_activity_frame_acceptance.rs` (approved by the operator 2026-12-04)
- `a_call_whose_result_is_twenty_kib_is_framed_under_the_broadcast_limit` — ❌ until implemented
- `a_small_call_is_framed_with_every_field_but_its_bodies` — ❌
- `a_call_whose_changed_paths_exceed_the_limit_is_framed_with_the_first_of_them` — ❌
- `a_tail_returns_only_the_calls_appended_since_its_last_read_and_reads_only_their_bytes` — ❌
- `a_row_still_being_written_is_left_for_the_next_read` — ❌
- `a_completion_appended_with_its_start_returns_the_call_once_in_its_latest_state` — ✅ regression guard (today's whole-file read already satisfies it; the tail must keep it)
- `a_tail_over_a_truncated_log_reads_it_again_from_the_start` — ✅ regression guard

## Technical Debt & Production Readiness

- **Link revisions (6h):** (1) no proto change — the frame is the existing record with bodies unset and
  paths trimmed; no consumer reads byte sizes or a truncation flag (PRD acceptance criteria updated);
  (2) the node now also owns `tddy_fs::Fs::read_from` and `MemFs::bytes_read` — without a ranged read the
  tail could not avoid re-reading the file; complexity re-scored 3 → 4. Still standalone: no other node
  touches `tddy-fs` or this module.
- **Shared-file note:** `session_room.rs` is also edited by n3 (#1135) and n11 (#1143); whichever merges
  second rebases.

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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
