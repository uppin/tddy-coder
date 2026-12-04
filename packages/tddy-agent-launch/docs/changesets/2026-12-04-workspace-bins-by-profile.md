# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

`tests/support/mod.rs` `built_binary` delegates to `tddy_workspace_bins::built_workspace_bin`:
the binary comes from the profile directory the test itself was built into (or
`TDDY_WORKSPACE_BIN_DIR`), and a missing one is a stated failure naming the cargo command.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
