# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The tools binary in `telegram_start_agent_from_spec` comes from
`tddy_workspace_bins::workspace_bin("tddy-tools")` instead of a literal `target/debug` join.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
