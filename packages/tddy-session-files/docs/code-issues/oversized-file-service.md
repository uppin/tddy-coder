# oversized-file: service.rs

**Location:** `packages/tddy-session-files/src/service.rs`
**Category:** oversized-file
**Detected:** 2026-12-26 by the `/pr-wrap` step 3.5 file-length gate on #1383 (`#flat-deps` 13/15)
**Metrics:** **590 production lines** (counted to the first `#[cfg(test)]`) · budget 500
**Thresholds breached:** length 590 > 500
**Restructure:** not designed
**Status:** Open — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-26 | 590 | first record; 585 before #1383, +5 (the filesystem port). Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 605 → 605 | #1456 (`#flat-api` 1/9): touched by it and **unchanged by it** — the mechanical `tddy_service::` → `tddy_service_interface::` path rename only (rustfmt reflow on the renamed lines). Still over budget, stays open |
| 2026-12-28 | 604 | **better** by 1 (605 → 604): #1488 (`#flat-ports` 16/16) — the sessions base is the configured data root, so the per-user `sessions_base_for_user` derivation went from `sessions_base`. Still over budget, stays open |
| 2026-12-28 | 604 → 606 | **worse** by 2: #1539 (`#flat-t4` 1), rustfmt wraps the longer `tddy_changeset_api::api::session_lifecycle` import; no content added. Still over budget, stays open |
| 2026-12-31 | 622 → 628 | **worse** by 6: #1636 (`#flat-t4` 23c), the `worktree_files` port and its two uses. Split deferred (`docs/dev/todo/2026-12-31-flat-t4-n23c-oversized-files.md`) |

## What the tool found

The module holds `SessionFilesServiceImpl` and its `SessionFilesService` trait implementation.

## What would close it

A measured count at or below 500, by moving the bodies of one group of RPCs (context files, or staged attachments) into a submodule, the trait impl keeping delegating stubs.
