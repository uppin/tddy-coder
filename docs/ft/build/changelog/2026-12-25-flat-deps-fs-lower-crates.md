# 2026-12-25 — A change to the disk adapter no longer rebuilds nine more crates

**Product area:** build

Nine more low-level crates, among them the build engine, git, LSP and session storage, depend on the filesystem port
(`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes.
Behaviour is unchanged.
