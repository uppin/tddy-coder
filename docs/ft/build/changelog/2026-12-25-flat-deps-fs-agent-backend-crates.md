# 2026-12-25 — A change to the disk adapter no longer rebuilds eleven more crates

**Product area:** build

The agent-backend, coding-agent-specs, workflow-engine, presenter, sandbox-recipes, service, GitHub, LiveKit,
projects, session-sync and LSP-executor crates depend on the filesystem port (`tddy-fs-contract`) instead of on
`tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes. Behaviour is unchanged.
