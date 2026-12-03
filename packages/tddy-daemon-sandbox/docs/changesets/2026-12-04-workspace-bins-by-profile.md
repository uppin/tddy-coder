# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

The sandbox-runner and tools paths in the sandbox acceptance suites — including the
`#[cfg(test)]` helper in `src/sandbox_session.rs` — come from `tddy_workspace_bins::workspace_bin`
instead of literal `target/debug` joins, so the suites run against the profile they were built
with. Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
