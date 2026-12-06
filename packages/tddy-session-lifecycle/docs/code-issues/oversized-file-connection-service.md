# oversized-file: connection_service.rs

**Location:** `packages/tddy-session-lifecycle/src/connection_service.rs`
**Category:** oversized-file
**Detected:** 2026-10-07 — `/pr-wrap` step 3.5 on `#carve` 18/21 (#533), re-measured with the change history's `loc.py`
**Metrics:** **525 production lines** by the changeset's counter (2026-10-09; 582 on `origin/master` before #536; the 508 / 503 below are an earlier counter) · budget 500 (the inline-test-block rule; the naive count to the first `#[cfg(test)]` reads 18)
**Thresholds breached:** length 525 > 500
**Restructure:** group the facade blocks by receiver (see "What would close it"); #536 has landed the moves, so the re-measure the earlier note waited for is done: 525
**Status:** Open — partially fixed by #924 (`#remote-shell` 8/11): restored to below its before-the-stack measurement (431 by `restructure lines`); still over 500 by the whole-file count — **unclaimed** · touched by #1048 (`#fs-port` 4/13, +2, still over; see the 2026-11-27 row)
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Production lines | Note |
|---|---:|---|
| 2026-10-07 | 497 | `origin/master` (`480c8448`), before `#carve` 18/21 |
| 2026-10-07 | 503 | `#carve` 18/21: **+6**, three `mod` declarations (`split_ports`, `attached_initial_prompt`, `svc_split_delegators`) and their blank lines. **Crossed 500** |
| 2026-10-07 | 508 | `#carve` 19/21 (#534): **+5** over 503 — three `mod` lines (`launch_ports`, `svc_launch_delegators`, `svc_resume_sandboxed_claude_cli_session`) and their blank lines. Already over 500; growth deferred again, unchanged reason: #535 and #536 also edit this file. (A re-count at `/pr-wrap` step 3.5 with the inline-test-block rule read 504 → 509 on the same two trees; the +5 agrees, the base differs by one) |
| 2026-10-08 | 510 | 509 on `origin/master` → 510 after `#keyring` 9/9 (#516): **+1**, a `mod` line for the new host-session modules (inline-test-block rule). Already over 500; growth is incidental and the split stays with this record's own follow-up |
| 2026-10-08 | 513 | `#carve` 20/21 (#535): **+3** over 510 (`origin/master` after `#keyring` 9/9) — three `mod` lines (`svc_ensure_project_available_for_start`, `svc_index_workspace_worktree`, `daemon_hook_urls`). Still over 500; growth deferred again, unchanged reason |
| 2026-10-09 | 525 | `#carve` 21/21 (#536): **582 on `origin/master` (`468b368f9`) → 525**, by the changeset's counter (any line outside an inline `#[cfg(test)] mod … { }` block; the rows above used a counter that reads lower, so they are not comparable with these two). **−57**: the `mod` / `pub use` lines of every topic that moved out are gone, replaced by the facades (`pub use tddy_*::{…}`, 37 named modules nothing else names, and four `#[cfg(test)]` glob re-exports). **Still over 500, by 25**; the file now holds `DaemonSessionHost`, the receivers' facades and the wiring declarations. Remaining split: group the facade blocks by receiver into one declaration file each (`extract_module`), no node in flight edits this file |

| 2026-10-20 | −1 | `#satellite` 11/13 (#633): the `pub use tddy_daemon_livekit::first_admission_token;` re-export is gone with the module (`git diff --numstat`: 0 added, 1 removed; `loc.py` not re-run). Still over 500 |
| 2026-10-20 | +5 | `#satellite` 12/13 (#634): the host's `split_rooms: Arc<dyn SplitRoomHosting>` field and its doc comment (`git diff --numstat`: 5 added, 0 removed; `loc.py` not re-run). Grown; not split here, because #633 and #635 in the same stack touch this file |
| 2026-10-21 | −29 | `#satellite` 13/13 (#635), by `git diff --numstat` (26 added, 55 removed; `loc.py` not re-run): the plugin imports, the frame-headroom assert and `activity_delta_frames` leave (the assert to `tddy-daemon-livekit`), and the room fields become ports (`room_directory`, `room_tokens`, `room_connector`, `session_delta_stores`, `room_broadcast`, `session_rooms`, `session_admissions`). Narrowed, still over 500 by the record's counter |
| 2026-10-24 | +7 | `#coagents` 2/8 (#721), by `git diff --numstat` (7 added, 0 removed; `loc.py` not re-run): the host's `coding_agent_launcher` field and its doc comment, and the `tddy_session_agents::coding_agent` re-export `ListSubagents` uses. Grown; not split here, because `#coagents` 4/8 (`conversation-bubble`) in the same stack also edits this file |
| 2026-10-22 | ±0 | `2026-10-22-telegram-satellite`: the presenter-sink field becomes `operator_channel: SharedOperatorChannel`, doc line reworded (`git diff --numstat` 2/2; `loc.py` not re-run). Still over 500 |
| 2026-10-25 | +3 | `#coagents` 7/8 (#726), by `git diff --numstat` (3 added, 0 removed; `loc.py` not re-run): the host's `approval_routes` field and its doc comment. Grown; not split: deferred to the `#coagents` sweep node by the developer (2026-10-25) |
| 2026-11-06 | −1 | **better by one line** by `git diff --numstat` (the counter this record uses was not re-run): #823 (`#agent-tools` 17/19) re-exports three fewer `tddy_agent_launch` modules (one line fewer); its new `stack_child_spawn_agent_tests` declaration is under `#[cfg(test)]` |
| 2026-11-06 | +3 | by `git diff --numstat` (counter not re-run): #824 (`#agent-tools` 18/19) declares `pub mod operator_session_starter` with its doc line and a blank. Grown; not split: restructuring deferred to the `#agent-tools` sweep node (n20) by the developer |
| 2026-11-07 | ±0 | by `wc -l` (554 → 554 total lines; counter not re-run): #830 (`#agent-tools` 22/28) makes `coding_agents` non-optional; the field's doc comment is reworded at the same length. Touched, unchanged |
| 2026-11-16 | +6 | #921 (`#remote-shell` 7/7), by `git diff --numstat` (6 added, 0 removed; the record's counter not re-run): the host's Coder credential field and its re-exports. Still over 500 by the record's counter; not split here |
| 2026-11-16 | 433 → 431 by `restructure lines` (558 → 556 whole file) | #924 (`#remote-shell` 8/11) sweep: the re-export block this stack lengthened moved with its neighbours into a module the facade re-exports. Restored to below its before-the-stack measurement; still over 500 by the whole-file count, so this record stays open on the remainder |
| 2026-11-24 | +4 (575 → 579 whole file, `wc -l` on `origin/master` `df43ffc6c` and HEAD) | #1032 (session close): the host's `session_closes` field with its doc comment and the `svc_close_session` module line. Grown; not split — the close's own code lives in `svc_close_session/` |
| 2026-11-27 | +2 (whole file, `git diff --numstat`: 3 added, 1 removed) | #1048 (`#fs-port` 4/13): `mod svc_close_session` becomes `pub mod` with its two-line port-seam comment, so the `fs_port` integration suite can drive `conversation_directory_names_on` through it. Touched, grown by two; still over 500 by the record's counter. Not split here — no other `#fs-port` node touches this file, but the file's own follow-up (group the facade blocks by receiver) owns the seam |
| 2026-12-03 | ±0 (whole file; one `mod` line, `svc_automations_wiring`, moved to its alphabetical place by `cargo fmt`) | #1097 (`#automations` 2/4): the automations accessors live in `connection_service/svc_automations_wiring.rs` as this record's DURING condition asked; the file itself only carries the declaration. Unchanged, still over 500 |
| 2026-12-06 | −7 (604 → 597 whole file, `wc -l` on the merge base `4d38462e8` and HEAD; `git diff --numstat`: 2 added, 11 removed) | #1155 (lazy code index): the worktree-observer field, its doc comment and `mod svc_worktree_observer_wiring` are gone with the session-start warm. Narrowed, still over 500 |
| 2026-12-06 | ±0 (whole file; one `mod` line, `svc_metrics_store_wiring`, moved to its alphabetical place by `cargo fmt`) | #1144 (`#bounds` 12/13): the metrics store's accessors live in `connection_service/svc_metrics_store_wiring.rs` (+21 there); the facade carries only the declaration. Unchanged, still over 500 — deferred to the #bounds sweep node (operator 2026-12-05) |

## What grew it

The file holds the `DaemonSessionHost` struct, its `mod` and `pub use` lines, and what little else a host
needs. Every in-place conversion node of the `#carve` stack adds the modules it creates, so the file grows by
about three lines per node while the node removes nothing from it. `#carve` 18/21 added three modules to put
the split topic's handle, its moved-down `attached_initial_prompt` and the one test-only delegator in
their own files.

## What would close it

- **After the stack lands:** #536 moves the converted topics out of this crate, which removes their `mod`
  lines. Re-measure then; if the file is at or under 500, record the number and delete this record.
- **If it is still over:** group the `mod` declarations by topic into one declaration file per topic, with the
  engine (`extract_module`), after the stack so the rename fallout meets no open PR.

Related: [`2026-09-24-lifecycle-files-over-the-400-line-target`](../../../../docs/dev/todo/2026-09-24-lifecycle-files-over-the-400-line-target.md)
(the 2026-10-07 status section).

## Measurement update 2026-10-17 — clone passphrase prompt

**Regressed by four lines**, by `git diff --numstat` (the counter this record uses was not re-run): the `askpass` field on
`DaemonSessionHost` with its doc comment, and `mod svc_askpass_wiring;`. The builder that sets it lives in the new
`connection_service/svc_askpass_wiring.rs`. Not claimed by any PR; deferred with the other oversized files this change touched in
`docs/dev/todo/2026-10-17-oversized-files-this-change-grew-by-wiring.md`.

## Measurement update 2026-12-05 — WatchSessions feed registry (`#bounds` 6/13, #1138)

By `git diff --numstat` against `origin/master`: **+2, 0 removed** — the `session_list_feeds:
Arc<SessionListFeeds>` field on `DaemonSessionHost` with its one-line doc. The registry state must
persist per host across the per-call `LaunchSessions` clones that share it, and the struct lives
in this file, so the field is the unavoidable minimum (operator-accepted 2026-12-05); every feed
behaviour lives in `tddy-agent-launch`'s own modules. Still over 500; not claimed.

## Measurement update 2026-11-20 — tmux tab re-attach (`#session-liveness` 2/4)

By `tddy-tools restructure lines`: **434 → 437**. The three lines are `mod svc_reattach_live_tmux_tabs;` and its
`pub use` of the report types; the re-attach itself lives in the new `connection_service/svc_reattach_live_tmux_tabs.rs`,
as the changeset required. Still under 500 by this metric; the whole-file count this record's status names is unchanged in kind.
Not claimed, no other change.
