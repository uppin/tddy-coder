# oversized-file: service.rs

**Location:** `packages/tddy-worktree-service/src/service.rs`
**Category:** oversized-file
**Detected:** 2026-09-24 — `/pr-wrap` step 3.5 file-length gate on #509 (`#keyring` 2/9), production lines counted to the first `#[cfg(test)]`
**Metrics:** **698 production lines** (2026-12-01, the worktree free-space PR; 681 at 2026-11-24, `feature/session-close-and-remove`; 679 at 2026-11-23, #1022; 831 at 2026-11-21, #975; 883 at 2026-11-21, #970; 808 at 2026-10-25, #752; 772 at 2026-10-18, #625; 777 at 2026-10-04, #571; `awk '/#\[cfg\(test\)\]/{exit} {n++} END{print n}'`; 752 at 2026-09-24) — originally **752 production lines** of 752 total (no `#[cfg(test)]`; 0 test lines) · budget 500 · **1.4× over**
**Thresholds breached:** length 698 > 500
**Restructure:** not designed
**Status:** Open — regressed 2026-12-01 by 6 lines (692 → 698: the free-space field pass-through in the row builders, mechanical wiring inside the trait impl); regressed 2026-11-24 by 2 lines (679 → 681: two calls in the trait impl, `feature/session-close-and-remove`); narrowed 2026-11-23 (#1022: 897 → 679, seam W moved the inherent impl to `service/host.rs`); the remainder is the `impl WorktreeService` trait impl (seams B, C), which the engine cannot cut — no hand move consented (D2). **TODO:** re-measure after the engine can extract from trait impls (`docs/dev/todo/2026-11-14-restructure-engine-no-extract-for-guarded-ranges.md`). Earlier: partially fixed 2026-11-21 (#975: 883 → 831); engine defect: `docs/dev/todo/2026-11-21-restructure-engine-refuses-the-target-parity-splits.md`
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seam table is a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-24 | 752 | first detection. The size predates #509 (753 at merge-base `4e7157d2`). #509 changed 1 line (0+/1−), dropping `.map(str::to_string)` from `authorize`'s `os_user_for_github` chain. It did not grow the file |
| 2026-10-04 | 777 | 752 at the base `c3567fde` → 777 after #571 (`#live-plan` 12/15): +25 lines, the session-ownership helper `session_dir_for` / `resolve_owned_session_dir`. Grown; the split is deferred because dependent #572 touches this file (the stack rule). Not claimed by any PR. The seam line ranges above predate this growth and must be re-derived |
| 2026-10-18 | 772 | 777 at the base → 772 after #625 (`#satellite` 3/13): −5 lines. The local `WorktreeRoomCloser` trait and `NoSessionRooms` became re-exports of the `SessionRooms` port. Improved, not clean; the split is still deferred (dependents of the `#keyring` stack touch this file) |
| 2026-10-25 | 808 | **regressed by #752** (`#start-parity` 3/9): 772 → 808 (+36) — `resolve_main_repo`'s body became the public `project_main_repo_on_host` (the project-home worktree tools resolve the same main repo), the `worktree_size_calculator()` accessor, and `stream_worktree_stats` reading its first frame through `worktrees::project_worktree_snapshot`. **Split deferred by developer instruction**: later `#start-parity` nodes (8/9 `disk-refresh`, 9/9) import `project_main_repo_on_host` from this module, so a move here breaks each of them on rebase. Seam ranges above need re-deriving |
| 2026-11-21 | 883 | **regressed by #970** (`#target-parity` 2/7): 808 → 883 (+75) — the `target_shells` field and `with_target_shells` builder, `shell_of_target` / `target_session_of`, and the target dispatch at the head of `remove_worktree`, `clean_worktree` and `restore_session_worktree`; the work itself is in the new `target_worktrees.rs`. **Split not done here**: the file is stack-shared with `#target-parity` 7/7 (#975), so it is recorded, not split, under the stack rule |
| 2026-11-21 | 831 | **improved by #975** (`#target-parity` 7/7): 883 → 831 (−52). Seam A — `blocking_within`, `proto_worktree_size_status`, `worktree_row_from_diff`, `map_remove_worktree_error`, `map_clean_worktree_error` — moved to `service_helpers.rs`; n7's target-row code lives in `target_worktree_stats.rs`, with two call sites, `sessions_dir_of` and one bus accessor here |
| 2026-12-25 | 705 | **worse** by 4 (701 → 705): `#flat-deps` 2/15 (#1372) threads `git: &GitProgram` through it (signature growth); split deferred, see the PR |

| 2026-11-21 | 831 | unchanged by the `#target-parity` sweep: **split attempted and refused by the engine** — see below |
| 2026-11-22 | 897 | **regressed by #1005** (`#workqueue` 4/14): 831 → 897 (+66). This PR's four inspector RPCs had taken the file to 986; their bodies (`session_sync` and the PR stream, 115 lines) now live in the child module `service/inspector.rs`. What stays here: the four delegating trait methods and the stream's associated type, the `pull_requests` field and `attach_pull_requests`, and imports. The pre-existing seams are untouched, because they wait on the engine (status above) |

| 2026-11-23 | 679 | **narrowed by the `#workqueue` sweep** (#1022): 897 → 679 (−218). Seam W — the whole inherent `impl WorktreeServiceImpl` — moved to `service/host.rs` (257 lines) with `extract_module` + `to_file`, which the engine accepted (`check --deep` clean, apply compiled). Still **over budget**: the `impl WorktreeService` trait impl (seams B and C above) stays, and the engine still cannot cut it |
| 2026-11-24 | 681 | **regressed by 2** on `feature/session-close-and-remove` (the session close-and-remove PR): 679 → 692 (+13) at its tip, the `forget_a_recorded_removal` helper and its two calls in `RestoreSessionWorktree` (local and target paths), which clear the `worktree-removed` marker. `/pr-wrap` step 3.5 moved the helper to `service_helpers.rs` with `move_item` (`check --deep` clean, apply compiled): 692 → 681. The two `forget_a_recorded_removal(&session_dir)?;` lines stay, because they sit in the `impl WorktreeService` trait impl, which the engine still cannot cut |
| 2026-12-01 | 698 | **regressed by 6** by the worktree free-space PR: 692 → 698 (+6) — the `WorktreeRow` builder in `ListWorktreesForProject` and the two `worktree_row_from_diff` call sites in `StreamWorktreeStats` gained the `filesystem_free_bytes` / `filesystem_total_bytes` pass-through, mechanical field wiring inside the trait impl the engine still cannot cut; the free-space work itself is in `filesystem_space.rs` and `worktree_sizes.rs`, as the planning cross-check required |
| 2026-12-10 | 701 | **regressed by 3** by #1193 (`#key-unlock` 5/7), within the operator's allowance for this file (one field, one constructor `None`): the `git_key_gate` field the worktree sync's settle reads, plus the `mod git_key_gate;` declaration for the submodule that carries the builder (`service/git_key_gate.rs`) and the settle call (`service/inspector.rs`). Everything else of the feature went to new files |
| 2026-12-26 | 705 → 727 | **worse** by 22: `#flat-deps` 7/15 (#1377) passes the git program in (`git: &GitProgram` or a resolver; signature growth, no concern moved in). Not split: [2026-12-25-git-program-threading-grew-oversized-files.md](../../../../docs/dev/todo/2026-12-25-git-program-threading-grew-oversized-files.md) |
| 2026-12-26 | 729 | **worse** by 2 (727 → 729): `#flat-deps` 9/15 (#1379), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 733 | **worse** by 4 (729 → 733): `#flat-deps` 10/15 (#1380), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-26 | 737 | **worse** by 4 (733 → 737): `#flat-deps` 13/15 (#1383), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-27 | 737 | **unchanged** by #1457 (`#flat-api` 2/9): the idle tracker's import switched from `tddy-task` to the library part `tddy-task-idle`, same line count. Not split here |
| 2026-12-28 | 737 → 745 | **worse** by 8: #1481 (`#flat-ports` 10/16) — the service holds the injected `HeldSessions` port (`live_sessions` via the kernel api) beside the `Fs` port (field, constructor parameter, default `NoHeldSessions`). Not split: stacked #1488 (kernel-peers) shares the file; deferred to the stack sweep |
| 2026-12-31 | 743 → 745 | **worse** by 2 in #1635 (`#flat-t4` 23b): the two removed modules' paths. Split not done: the node adds only injection |
| 2027-01-02 | 745 → 756 | **worse** by 11 in #1706 (`#queue-truth` 10/12): the `worktree_changes` listener field and the three `announce_change` calls after a successful remove, clean and restore, inside the trait impl the engine cannot cut; the builder and the announcement helper are in `service/host.rs`. Split not done: the file's remainder is the trait impl, see above |

## Engine refusal (2026-11-21)

Seam C's first method, `list_worktree_directory`, as the record prescribes: `read_fields_through`
(`expr: self`, `name: service`) then `extract_method` over the same item-relative range of the body, one
`group`, with the warm index daemon:

```text
$ ./dev target/debug/tddy-tools restructure check tmp/restructure/service-c1.jsonl --deep
   note: read_fields_through: rebound every self (2 sites) through `service`
1: group `c1` is refused whole, because a member of it is: op 1: this seam cannot be cut here: rust-analyzer offers no "extract into function" assist for the given range (it offered: Extract into variable)
Error: 1 finding(s) — see above. Nothing was written.
```

A second item anchor shifted past the inserted `let` cannot be written: item anchors resolve against
the tree the run opens on, and a range without a fingerprint is refused as malformed.

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| B | stats and size, from the `WorktreeService` impl: `stream_worktree_stats`, `calculate_worktree_size` (L610–751) | ~140 |
| C | file reading: `list_worktree_directory`, `read_worktree_file`, `stream_read_worktree_file` (L505–609) | ~105 |
| — | stays: struct, builders and auth/resolve helpers (L44–211), plus list/remove/clean/restore (L311–504) | — |

Seams B and C sit inside a trait impl. Their bodies move to free functions and the impl keeps delegating stubs. Seam A is done (#975). **B+C alone land near 590 lines, not 440** (re-measured 2026-11-21): the five trait-method signatures, their doc comments and the delegating calls stay. A third seam is needed — the inherent resolve helpers (`target_session_of`, `resolve_main_repo`, and the free `project_main_repo_on_host`, about 110 lines) through `move_impl_members` / `move_item` into a child module of `service`. Prove the seams with `restructure check --deep` before applying them.

**Stack constraint:** `#keyring` dependents #510–#516 are still open, so no split lands until that stack does. `#keyring` 3/9 (#510) touches this file, so a split now would conflict with it.
