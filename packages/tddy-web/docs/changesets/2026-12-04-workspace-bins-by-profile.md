# 2026-12-04 — Test fixtures find workspace binaries through TDDY_WORKSPACE_BIN_DIR

**Type:** Refactor

`cypress.config.ts`, `cypress/scripts/run-auth-e2e.mjs` and
`playwright/concurrent-sessions.pw.ts` resolve `TDDY_WORKSPACE_BIN_DIR` for the tddy-coder,
tddy-daemon, tddy-demo, tddy-demo-tui and echo_terminal paths, defaulting to the checkout's
`target/debug`. The config no longer guesses debug-over-release by probing the filesystem — CI
names the directory. Cross-package entry:
`docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
