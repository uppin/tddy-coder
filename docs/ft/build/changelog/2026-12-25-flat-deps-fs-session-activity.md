# 2026-12-25 — A change to the disk adapter no longer rebuilds the session activity, sandbox, LiveKit and roster crates

**Product area:** build

The session activity, session agents, CLI sessions, daemon sandbox, macOS sandbox, daemon LiveKit and host roster
crates depend on the filesystem port (`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no longer rebuilds them
when the disk adapter changes. Behaviour is unchanged.
