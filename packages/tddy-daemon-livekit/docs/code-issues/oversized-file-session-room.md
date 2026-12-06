# oversized-file: session_room.rs

**Location:** `packages/tddy-daemon-livekit/src/session_room.rs`
**Category:** oversized-file
**Detected:** 2026-09-23 — `/pr-wrap` file-length gate on #508 (`#keyring` 1/9)
**Metrics:** **2,657 production lines** (2,752 total, first `#[cfg(test)]` at `:2658`) · budget 500 · **5.3× over**
**Thresholds breached:** length 2874 > 500
**Restructure:** required — `extract_module --to_file` seams, designed below, not applied
**Status:** Open — regressed 2026-12-06 (+33 in #1145, `#bounds` 13/13; the publish-failure counting and the room guard); narrowed 2026-12-05 (now 2,657 production lines after merging #1134's `ActivityTail` adoption into #1135 and dropping the poll's then-dead `session_dir` field); narrowed 2026-12-04 (−19 vs master, #1135, `#bounds` 3/13; 2,663 production lines); narrowed 2026-10-21 (−205, #635, `#satellite` 13/13); regressed 2026-10-17 (+61 from #623, `#satellite` 1/13; deferred with the developer's consent), then narrowed 2026-10-20 by #633 (2,935 → 2,885) and #634 (2,885 → 2,857), regressed 2026-11-26 (+25 in #1047, deferred to the post-stack sweep), still over 500; **unclaimed** · pre-existing; #508 rewrote comments only (net 0 lines)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-23 | 2,874 | master 2,874 → 2,874 after #508 (measured on `4e260d7f`, after #520) — six comment lines re-pointed from the shared secret to the per-daemon key; split deferred to a follow-up after #keyring lands because dependents #509–#513 touch it |
| 2026-10-17 | 2,874 → 2,935 (+61) | `#satellite` 1/13 (#623): `RoomOpenFailure` and `open_staged` / `ensure_open_staged`, which tag a failed open with the stage that failed so only a server failure reports LiveKit unreachable. The new reach logic itself went in `session_reach.rs`, as planned. Grown; split deferred with the developer's consent — `docs/dev/todo/2026-10-17-satellite-1-left-files-over-the-500-production-line-budget.md` |

| 2026-10-20 | 2,935 → 2,885 (−50) | `#satellite` 11/13 (#633): `WorktreeSnapshot` moves to `tddy-daemon-kernel::worktree_snapshot` and `OpenedSessionRoom` to `tddy-daemon-extensions` (re-exported here); the registry gains the `agents_outbox` field. Smaller, still 5.8× over. Seam A starts at the measurement functions now that `WorktreeSnapshot` is gone |
| 2026-10-20 | 2,885 → 2,857 (−28) | `#satellite` 12/13 (#634): `SessionTokenMinter` and `RemoteSnapshotSource` move to `tddy_daemon_extensions::split_rooms` (re-exported here), and `WorktreeSnapshot` is defined there too (the kernel re-exports it). Smaller, still 5.7× over. Not split here: #633 and #635 in the same stack touch this file |
| 2026-10-21 | 2,857 → 2,652 (−205) | `#satellite` 13/13 (#635): the measurement functions (`snapshot_worktree*`, `git_output`, `git_stdout*`, `numstat_within`, `untracked_file_count`) move to `tddy_worktree_service::worktree_measurement` (re-exported here), `session_type_is_facilitated_here` to `tddy-agent-launch`, `OpenedSessionRoom` becomes `OpenedRoom`. Smaller, still 5.3× over; seam A's measurement half is gone |
| 2026-11-26 | 2,657 → 2,682 (+25) | **worse** by 25 in #1047 (`#fs-port` 3/13): the WIP scratch-index seeding through the port (`seed_scratch_index_on` + `MemFs` behaviour test). Not split here: only this node touches this file in the stack, but a 2,682-line split buries the migration diff — deferred to the sweep node after the stack lands |
| 2026-12-04 | 2,682 → 2,663 (−19) | #1135 (`#bounds` 3/13): the PR's probe/poll code first took the file to 2,771; checkout measurement (`MeasuredWorktree`, `Measurement`, `WorktreeSource`, `LocalCheckout`) then moved to `session_room::checkout_measurement` and `SessionRoomPoll::finish_measured_tick` was extracted (engine moves; `restructure verify`: every statement accounted for), ending below master. Smaller, still 5.3× over; the standing split below is unchanged |
| 2026-12-04 | 2,682 → 2,676 (−6) | #1134 (`#bounds` 2/13): the poll's whole-file activity read is replaced by `ActivityTail` (owned by `session_activity_feed`), so `session_room.rs` net-shrinks as planned. Smaller, still over budget; unchanged in kind |
| 2026-12-05 | 2,663 + 2,676 → 2,657 | #1135 merge of master (with #1134 landed): both sides kept — `ActivityTail`/`activity_frame` adoption and the checkout probe (`Measurement::NotARepository`, `finish_measured_tick`, `session_room::checkout_measurement`); the poll's `session_dir` field, read only by the pre-`ActivityTail` log read, was then dead and removed (−5). Merged file is below both parents. Smaller, still 5.3× over; the standing split below is unchanged |
| 2026-12-05 | 2,657 → 2,657 (±0) | #1143 (`#bounds` 11/13): outbox deregistration wiring (`agents_outbox` becomes `OnceLock<Arc<RoomOutbox>>`, `close` and the serve task deregister) offset by deleting `QueuedBroadcast`; the file did not grow. Unchanged in kind, still 5.3× over. Split deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-06 | 2,657 → 2,690 (+33) | #1145 (`#bounds` 13/13): publish-failure counting at the two broadcast sites and the per-room `OpenRoom` guard on `SessionRoomTask`; the registry gains its metrics/open-rooms fields and `SessionRoomPoll` the metrics it counts with. Deferred to the #bounds sweep node (operator 2026-12-05) |

## What the gate found

Production lines are counted before the first `#[cfg(test)]`:

```
$ grep -n "^#\[cfg(test)\]" packages/tddy-daemon-livekit/src/session_room.rs | head -1
2658:#[cfg(test)]
```

The file holds five concerns that already meet at narrow interfaces, in contiguous runs of
module-level items (line numbers against the 2026-09-23 tree):

| Seam | Items | Approx. lines |
|---|---|---|
| A — worktree measurement | `WorktreeSnapshot` … `delete_wip_ref` (L81–394) | ~314 |
| B — the delta ring | `ActivityDelta` … `SessionDeltaStore` impl (L395–644) | ~250 |
| C — patch parsing | `PATCH_SECTION_HEADER` … `side_name_terminator_trimmed` (L645–930) | ~286 |
| D — git plumbing | `diff_between` … `git_output` (L931–1238) | ~308 |
| E — room hosting | `SESSION_ROOM_TOKEN_TTL` … `SessionRoomRegistry` impl, `create_room`, `join_room` (L1239–1937) | ~700 |

Seams A–D are free functions and plain types, so `extract_module --to_file` can address them;
E is the residue that stays. The three `complexity-session-room-*` records in this directory are
functions inside seams C and E.

⚠ Line numbers must be re-derived with `restructure anchors` before a plan is written — they will
move under the `#keyring` stack.
