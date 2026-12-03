# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The ACP-stub path in the five acceptance suites (`conversation_updates`, `main_agent_answer`,
`permission_defer`, `permission_frames`, `permission_yield`) comes from
`tddy_workspace_bins::workspace_bin("tddy-acp-stub")` instead of a literal `target/debug` join.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
