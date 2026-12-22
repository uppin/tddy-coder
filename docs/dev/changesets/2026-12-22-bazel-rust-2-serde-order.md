# 2026-12-22 — Bazel: serde-order

**Type:** Fix (test) and build infrastructure
**Streak:** `#bazel-rust-2` 6/19 (`serde-order`, #1309, standalone on `master`)

- **Rust (test only):** `tddy-coding-agent-specs` `slots::cursor::tests::a_server_without_env_is_registered_without_an_env_block` parses the rendered
  bytes to a `serde_json::Value` and compares it with a `json!` value, instead of comparing a string with sorted keys. It still asserts that
  no `env` block is rendered. `./dev cargo test -p tddy-coding-agent-specs --lib`: 94 pass; passes under Bazel (where `serde_json/preserve_order` is on).
- **`BUILD.bazel`:** the `unit_test_skips` entry and its comment are gone; `bazel/acceptance/serde-order.txt` lists the `-unit` target.
- **TODO:** `bazel-tests-tddy-coding-agent-specs` deleted (resolved here). `--all` passes.
- **Skill:** lesson 30 records the close.
