# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The sandbox-runner and tools paths in `sandboxed_codebase_seatbelt_acceptance` come from
`tddy_workspace_bins::workspace_bin` instead of literal `target/debug` joins.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
