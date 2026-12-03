# 2026-12-04 — Test fixtures find workspace binaries through TDDY_WORKSPACE_BIN_DIR

**Type:** Refactor

`wdio.conf.ts` resolves `APP_BINARY` from `TDDY_WORKSPACE_BIN_DIR`, defaulting to the checkout's
`target/debug` (where `e2e:build`'s `--features wdio` binary lands), instead of a literal join.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
