# complexity: add_project_to_host_at_project_coordinate

**Location:** `packages/tddy-daemon-rpc/src/project/coordinate_handlers.rs:203` — `add_project_to_host_at_project_coordinate` (now on `ProjectRpcHandler`)
**Moved:** 2026-09-23 by #520 (#carve 11) — from `packages/tddy-session-lifecycle/src/connection_service/project_coordinate_handlers.rs:189`; body unchanged except crate paths (`crate::livekit_peer_discovery` → `tddy_daemon_livekit::…`, `hooks_and_urls::` → `entries::`), which rustfmt re-wraps (178 → 174 lines)
**Category:** complexity
**Detected:** 2026-09-18 — targeted by `/jev-restructuring` sweep, measured by structural scan
**Metrics:** **178 lines** · **nesting depth 6** · 1 parameters · 9 branch/match lines · 15 early exits
**CRAP:** **CRAP 702** · complexity 26 · rank 7/50 in this crate · **never executed by any test**
**Thresholds breached:** length 178 > 60; nesting 6 > 4 (`/analyze-clean-code`)
**Restructure:** `extract_method` — `/code-restructuring` territory
**Status:** Open — partially fixed 2026-10-24 by #738 (153 → 119); still over the 60-line ceiling — **unclaimed**
**Verified:** ⚠ **not hand-verified** — metrics are machine-measured and re-derivable; the finding itself has not been read by a person

## Measurement history

| Run | Lines | Nesting | Branches | Early exits | Note |
|---|---|---|---|---|---|
| 2026-09-18 | 178 | 6 | 9 | 15 | first detection |
| 2026-09-23 | 174 | 6 | 9 | 15 | moved to `tddy-daemon-rpc` by #520, at `project/coordinate_handlers.rs:186`; −4 lines is rustfmt re-wrapping the shortened paths (`hooks_and_urls::` → `entries::`, `service_util::` dropped), no logic change. Nesting and early exits identical to the lifecycle original |
| 2026-09-24 | 174 | 6 | 9 | 15 | touched by #509 (`#keyring` 2/9) and **unchanged by it**: `let os_user = self` → `&self` (the live `users:` holder), same line count, nesting and exits; still at `coordinate_handlers.rs:186`. Hand structural scan (fn line to closing brace; nesting by indentation; `return`/`?` count), identical method on the merge-base with `origin/master` (`4e7157d2`) and HEAD. CRAP not re-run |
| 2026-10-24 | 119 | — | — | — | **Better, not clean** — #738 (`#start-progress` 5/8): the inline clone dispatch (supervisor / forked worker / in-process, each under `spawn_blocking_with_timeout` / `await_supervised_with_timeout`) became one call to `ProjectRpcHandler::clone_without_deadline` (42 lines, shared with `create_project_at_project_coordinate`, 109 → 75). 153 at the merge-base (`:191`), 119 at HEAD (`:203`), brace matching. The validation and idempotent-return legs remain inline. CRAP not re-derived |
| 2026-10-24 | 153 | — | — | — | touched by `fix-main-agent-harness-se-e79c8de0` (`c1df8e142..4348f160a`) and **unchanged by it**: one line in the `ProjectData` literal, `home_agent: None` → `home_session_id: None`. The function is 153 lines, fn line to closing brace at `:191`, at both revisions. `/analyze-code-issues` re-run on `tddy-daemon-rpc` (287 tests across 85 files, join 66.8%): complexity 23, **now entered** (CRAP **23**, rank 13/50; it was 702, never executed). That is owed to `tests/add_project_to_host_acceptance.rs`, which exists at the merge-base too, not to this branch |
| 2026-11-15 | 126 | — | — | — | **Worse by 6**: project soft delete. Adding a deleted project to a host that holds its tombstone restores it. The branch is one call to `restore_added_project` (`project/recreate.rs`); rustfmt wraps it to 3 lines, plus the guard. 120 at `origin/master` (`66bb45213`, `add_to_host.rs:13`), 126 at HEAD (`add_to_host.rs:13`), brace matching. CRAP not re-derived |
| 2026-12-10 | 135 | — | — | — | **Worse by 9** by #1193 (`#key-unlock` 5/7), as this changeset's prerequisite prescribed: the clone's SSH key settles first — in the helper of its own the prerequisite asked for (`project/git_key_settling.rs::settle_the_clone_key`), with **no branch added** to the function; the +9 (126 → 135 at `add_to_host.rs:13`, brace matching) is the settle call and the batch-mode env handed to `clone_without_deadline`. Not claimed |

## What the tool found

The body is **178 lines**, 3.0x the 60-line ceiling at which `/analyze-clean-code` says a function must be refactored.

The function carries **9 branch or match lines** and **15 early exits**
(`return` / `?`). Its file is 535 lines total, 535 of them production, with **no `#[cfg(test)]` block**, across 5 functions.

**How this was found.** `/jev-restructuring` ranked it 62 of 3,503 production units by
semantic shape (Jev classified it `tangled_dispatch`). That ranking is **targeting only** and appears
in no metric above — every number in this record comes from a structural scan and can be re-derived
without an API call.

## Why it matters here

Within its file this is the body a change to this area has to be read in full to modify safely.
With no unit test in the file, nothing catches a behaviour change made while restructuring it.

## What would close it

Bring it under the `/analyze-clean-code` thresholds — length 178 > 60; nesting 6 > 4 — by `extract_method`
along the branch structure. Anchor with `tddy-tools restructure anchors`, never by hand, then prove
the seam with `restructure check --deep` against a warm index (`./run-index-daemon`).

⚠ **Re-measure before acting.** This record was generated in a batch of 100 from one sweep. Confirm
the numbers still hold and that the finding is real before spending a PR on it — an unverified
finding is a lead, not an issue.

## Measurement update 2026-10-17 — clone passphrase prompt

**Regressed by one line:** 176 → 177 lines by brace matching (nesting 5, unchanged). A `CloneRequest` construction gained
`env: Default::default()`, the field the forked worker now carries. Not claimed by any PR.

## Measurement update 2026-10-23 — `#project-home` 1/7 (#696)

**Better, not clean:** 175 → 153 lines (same brace-matching count, merge-base `origin/master` and HEAD).
#696 adds `home_agent: None` to the project literal (+1) and replaces the inline peer-routing block
(eligible ids, `classify_peer_route`, the common-room check) with the shared
`ProjectRpcHandler::coordinate_route` in `project/coordinate_route.rs` (−23). Still over the 60-line
ceiling: the validation, idempotent-return and clone legs remain inline. Not claimed by any PR.
