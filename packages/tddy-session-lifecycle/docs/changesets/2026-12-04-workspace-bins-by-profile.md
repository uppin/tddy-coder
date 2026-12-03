# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

Fourteen suites' exec-by-path sites — the tools binary in the sandbox and CLI-harness suites, the
demo-TUI path, the daemon smoke test — now go through `tddy-workspace-bins`, including the
`#[cfg(test)]` helper in `src/connection_service/stack_child_spawn_agent_tests.rs` and
`acceptance_daemon` (whose `target/debug` fallback the pin test could not see). Every binary
resolves to the profile the test was built with.
Cross-package entry: `docs/dev/changesets/2026-12-04-snapshot-test-binaries-by-profile.md`.
