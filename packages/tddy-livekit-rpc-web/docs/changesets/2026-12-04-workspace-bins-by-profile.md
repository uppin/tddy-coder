# 2026-12-04 — Test fixtures find workspace binaries through TDDY_WORKSPACE_BIN_DIR

**Type:** Refactor

`cypress.config.ts` resolves the `echo_server` example from `TDDY_WORKSPACE_BIN_DIR`, defaulting
to the checkout's `target/debug` examples directory, instead of a literal join.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
