# 2026-12-22 — Shell-backed branch listing, default-remote detection, and path canonicalization

- Added `src/as_user_branches.rs`: `parse_recent_remote_branches`,
  `detect_default_remote_name_via_shell`, `list_recent_remote_branches_via_shell`, and
  `canonicalize_dir_via_shell`.
- Deduplicated `src/remote.rs::list_recent_remote_branches_skip` to call
  `parse_recent_remote_branches` (reducing `remote.rs` from 630 to 599 production lines).
- Added 6 integration tests in `tests/as_user_branches.rs`.
