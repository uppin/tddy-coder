# 2026-12-25 — A change to the disk adapter no longer rebuilds the daemon kernel, daemon auth, spawn, telegram, model registry or VM crates

**Product area:** build

The daemon kernel, daemon auth, spawn, telegram, model registry and VM crates depend on the filesystem port
(`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes.
Behaviour is unchanged.
