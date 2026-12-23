# 2026-12-22 — Bazel: `tddy-session-activity` unit test skipped under Bazel

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

Both planned exclusions (`antigravity_orchestrator_guard_acceptance`, `cursor_transcript_activity`) pass; the second with `test_data` for the sibling fixture. One in-crate test is skipped (`unit_test_skips`): `hook_request::tests::cursor_post_tool_use_parses_the_string_tool_output_into_the_result` expects sorted JSON keys, and crate_universe resolves features for the whole workspace, where tauri's build dependencies turn on serde_json's `preserve_order`; cargo `-p tddy-session-activity` does not. cargo still runs it.

## What would close it

Make the test independent of key order (compare parsed `serde_json::Value`s, not strings), then drop the skip. Alternatively resolve serde_json per package in crate_universe.
