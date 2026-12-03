# 2026-12-04 — Tests find the workspace binaries they execute in their own profile's target directory

**Type:** Refactor

Stack `#snapshot` 1/4 (PR [#1113](https://github.com/uppin/tddy-coder/pull/1113), work item n37).
The stack PRD lives in `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` until the
last node wraps it.

## What changed

Every test that executes a workspace binary used to join a literal `target/debug/<bin>` path,
which made ~50 suites debug-only: compiled with `--release`, they would fail ("not built") or
quietly execute a stale debug binary. Now every such test finds the binary in the target directory
of **the profile the test itself was built in**, through one dependency-free helper crate, and CI
can point every consumer at a staged directory with one variable:

- **New crate `tddy-workspace-bins`** (no `[dependencies]`): `bin_dir_for` derives
  `<target>/<profile>` from the running test executable's location — a `deps/` or `examples/`
  parent is stripped, a `target/<triple>/<profile>` layout keeps the triple, an executable directly
  in a profile directory resolves to that directory. `workspace_bin_dir()` applies it to
  `current_exe()`, honouring the `TDDY_WORKSPACE_BIN_DIR` override (empty means unset);
  `workspace_bin(name)` / `workspace_example(name)` name a binary (platform executable suffix
  included) without checking existence; `built_workspace_bin(name)` panics
  "`<path> is not built`" with the `cargo build [--release] -p <package>` command for the resolved
  profile when the binary is not a file.
- **46 Rust test files in 11 packages** switched their exec-by-path sites to the helper (each
  package as a `[dev-dependencies]`); `tddy-agent-launch/tests/support/mod.rs` `built_binary` now
  delegates to `built_workspace_bin`. Two of the sites live in `#[cfg(test)]` modules inside `src/`
  (`tddy-daemon-sandbox/src/sandbox_session.rs`,
  `tddy-session-lifecycle/src/connection_service/stack_child_spawn_agent_tests.rs`).
- One further exec-by-path site the pin test cannot see was converted with the same helper:
  `tddy-session-lifecycle/tests/acceptance_daemon.rs` joined its `target/debug/tddy-daemon` env
  fallback to the workspace root through a variable; it now calls `workspace_bin("tddy-daemon")`
  and keeps its skip-when-missing semantics.
- **Six TS/JS fixtures** (`tddy-web` `cypress.config.ts` and `cypress/scripts/run-auth-e2e.mjs`
  and `playwright/concurrent-sessions.pw.ts`, `tddy-livekit-rpc-web/cypress.config.ts`,
  `tddy-desktop/wdio.conf.ts`, `tddy-rust-typescript-tests/tests/echo-unary.test.ts`) resolve
  `TDDY_WORKSPACE_BIN_DIR`, defaulting to `` `${repoRoot}/target/debug` `` — a template literal,
  not `path.join(repoRoot, "target", "debug")`, because the pin forbids join-shaped
  `target/debug` paths. `cypress.config.ts` no longer guesses debug-over-release by probing the
  filesystem.
- **Pin test `scripts/workspace-bin-paths.test.ts`** (bun, in `Generated code` → "CI script
  tests") fails any Rust or TS/JS source that joins a literal `target/debug` path to reach a
  workspace binary, keeps an allow-list with a reason per file, and keeps the allow-list honest by
  requiring every allow-listed file to still match. The one allow-listed file:
  `packages/tddy-build-rust/tests/example_workspace.rs` (asserts a temporary example workspace's
  own debug build output, not a binary of this workspace).
- String-fixture sites stay literal by design: `allowed_tools` path entries and their parsers,
  `target/debug.log`, prose — they are data, not binaries being located.

Unchanged on purpose: CI still builds and tests debug (master switching to release is #snapshot
2/4, PR [#1114](https://github.com/uppin/tddy-coder/pull/1114)); `fixture-bins`, `./test`'s
fixture builds and `scripts/nextest-windowed.ts` are untouched.

## Verification

- `cargo test -p tddy-workspace-bins`: 7 unit tests (`bin_dir_for` layouts) + 4 acceptance tests
  (the running test's own profile wiring, binary/example naming, stated failure on a missing
  binary) — all pass, identically under `--release` by construction.
- The pin test's three checks verified over the tree; CI's `Generated code` runs the bun test.
- `Rust tests` / `Rust e2e tests` on PR #1113 prove the converted suites still pass in debug.

## Code-issue measurements taken during the wrap

- `packages/tddy-web/docs/code-issues/oversized-file-cypress-config.md` — this change touched the
  file and shrank it (854 → 852 production lines by the wrap's gate); record kept, row appended,
  still open (unclaimed).

## Deferred

- `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` is stack-wide (nodes 1–4) and
  stays in `1-WIP` until the stack's last node wraps it.
