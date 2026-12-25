# 2026-12-25 — Bazel builds the LiveKit client CLIs

`tddy-tools`, `tddy-coder`, `tddy-remote-git-repo` and `tddy-session-sync` (their `-cli` crates) build and test under
`scripts/bazel-acceptance.sh`, and tests that start binaries of several packages get one staged `TDDY_WORKSPACE_BIN_DIR`.
See [bazel.md](../bazel.md).
