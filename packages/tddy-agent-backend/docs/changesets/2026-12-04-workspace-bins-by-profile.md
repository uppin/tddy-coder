# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The ACP-stub path in `acp_driver_acceptance`, `acp_driver_stream_acceptance` and
`claude_acp_on_driver_acceptance` comes from `tddy_workspace_bins::workspace_bin("tddy-acp-stub")`
instead of a literal `target/debug` join, so the suite runs against the profile it was built with
(`--release` included). Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
