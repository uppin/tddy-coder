# 2026-12-22 — Bazel: `tddy-coding-agent-specs` in-crate test skipped under Bazel

**Category:** Future enhancement
**Source:** `#bazel-rust` 10/11 (PR #1301, `feature/bazel-rust/agent-backend`)

## Why it was deferred

`tddy-coding-agent-specs` builds under Bazel and every integration test runs there. One in-crate test is
skipped by full name (`unit_test_skips` in its `BUILD.bazel`); cargo still runs it (`./test -p tddy-coding-agent-specs`, CI).

| Test | Why it is skipped |
|---|---|
| `slots::cursor::tests::a_server_without_env_is_registered_without_an_env_block` | asserts `{"args":…,"command":…}` — sorted JSON keys — but under Bazel `serde_json` has `preserve_order` on, so the keys come out in insertion order (`command` first) |

crate_universe resolves features across the whole workspace, and `tauri-build` (through `schemars`'s
`preserve_order`) and `tree-sitter`'s build dependencies turn `serde_json/preserve_order` on; cargo only does
so when those crates are in the build (`cargo tree -p tddy-coding-agent-specs -e features -i serde_json`
shows it off). The test depends on a feature of a crate it does not name.

## What would close it

- **Make the test order-independent** — compare parsed `serde_json::Value`s (equal either way) instead of the rendered string, or render through a `BTreeMap` explicitly. That is a Rust change in a crate this streak does not touch.
- **Or** have the Bazel resolution leave `preserve_order` off for this crate (a `crate.annotation` cannot remove a feature; it would need a manifest per crate group).
