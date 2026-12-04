# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The demo-TUI path in `sandbox_runner_behavior_acceptance` comes from
`tddy_workspace_bins::workspace_bin("tddy-demo-tui")` instead of a literal `target/debug` join.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
