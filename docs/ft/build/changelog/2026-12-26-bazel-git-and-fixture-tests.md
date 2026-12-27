# 2026-12-26 — Bazel runs the git worktree and web-fixture tests

Bazel runs the git worktree suites, the three `tddy-tool-engine` suites that read a web package's files, the
`tddy-sandbox-runner` behaviour suite and a previously skipped `tddy-session-activity` test.

Two pull request checks also reach what they used to miss. A change to the Tauri Desktop crate alone runs the Rust
jobs (it was classified web-only), and so does a change to a web file that a Rust test reads.

See [build/bazel.md](../bazel.md).
