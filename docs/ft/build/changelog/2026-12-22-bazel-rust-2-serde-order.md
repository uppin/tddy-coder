# 2026-12-22 — Bazel runs the last in-crate test of tddy-coding-agent-specs

`tddy-coding-agent-specs`' `a_server_without_env_is_registered_without_an_env_block` compared a rendered Cursor `mcp.json` as a string, which
depends on whether `serde_json` keeps key insertion order, and Bazel turns that on workspace-wide. The test now compares the parsed JSON
values (equal in either order), runs under Bazel with no skip, and still passes under cargo. See [bazel.md](../bazel.md).
