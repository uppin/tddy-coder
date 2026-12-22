# 2026-12-22 — Bazel builds changeset, session-catalog, session-actions and session-worktree

`tddy-changeset`, `tddy-session-catalog`, `tddy-session-actions` and `tddy-session-worktree` build under
Bazel, with 33 test targets giving the same results as under cargo. `tddy-zed-extensions` stays on cargo
only: its wasm grammar support builds wasmtime's C API, whose build script runs `cmake`, which Bazel's
sandbox does not have. Two integration tests that need `tddy-testing-commons` and ten that run git stay on
cargo too, each named in its crate's TODO. See [bazel.md](../bazel.md).
