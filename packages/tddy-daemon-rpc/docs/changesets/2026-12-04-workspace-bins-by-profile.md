# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The exec-by-path sites in six suites now go through `tddy-workspace-bins`: the ACP stub in the
clone-placement suites, the sandbox-runner and tools binaries in the seatbelt suites, and
`a_built_binary`'s fallback in `in_jail_conversation_acceptance` (whose `CARGO_BIN_EXE_` branch
stays). Every binary resolves to the profile the test was built with.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
