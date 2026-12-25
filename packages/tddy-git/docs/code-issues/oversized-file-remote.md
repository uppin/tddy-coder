# oversized-file: remote.rs

**Location:** `packages/tddy-git/src/remote.rs`
**Category:** oversized-file
**Detected:** 2026-12-19 — `/pr-wrap` step 3.5 file-length gate on #1257 (`#deaf-peer` 1/5), production lines counted to the first `#[cfg(test)]`
**Metrics:** **630 production lines** of 948 total (first `#[cfg(test)]` at line 631) · budget 500 · **1.26× over**
**Thresholds breached:** length 630 > 500
**Restructure:** deferred by operator decision at #1257 wrap (DEFER, no split, keep growth minimal); this node added the runner as new module `remote_process.rs` (146 lines) and shrank `remote.rs` by a net 5 lines
**Status:** Open — **unclaimed**
**Verified:** ⚠ **not hand-verified** — the line count is machine-measured; the seam table is a first reading of the item list

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-19 | 630 | first detection, at #1257 wrap. #1257 changed 23+/28− (net −5): the bounded runner lives in new module `remote_process.rs`, `remote.rs` only re-routed its `.output()` call sites |
| 2026-12-25 | 650 | **worse** by 36 (614 → 650): `#flat-deps` 2/15 (#1372) threads `git: &GitProgram` through it (signature growth); split deferred, see the PR |

## What would close it — candidate seams (not proven)

| Seam | Items | Out |
|---|---|---|
| A | the fetch family (L115–330: `fetch_chain_pr_integration_base*`, `fetch_ref_for_workflow*`, `fetch_origin_master*`, `fetch_integration_base*`, `fetch_selected_branch_before_checkout*`, `branch_resolves_locally`) | ~215 |
| B | push (`push_new_branch_to_remote*`, `push_new_branch_to_origin*`, L331–393) | ~60 |
| C | base-ref resolution (`resolve_default_integration_base_ref*`, `remote_ref_exists`, `remote_branch_ref_sha`, L395–558) | ~160 |
| D | branch listing (`list_recent_remote_branches*`, L560–630) | ~70 |

`git_remote_command` / `batch_mode_ssh_command` (L34–113) stay as the shared command construction. Prove the seams with `restructure check --deep` before applying them.
