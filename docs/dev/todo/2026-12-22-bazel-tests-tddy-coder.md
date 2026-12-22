# 2026-12-22 — Bazel: `tddy-coder` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-coder` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-coder`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-coder/tests/acp_backends_from_spec_acceptance.rs` | runs a workspace binary; writes and runs an executable |
| `packages/tddy-coder/tests/agent_registry_cli_acceptance.rs` | spawns a child process; runs git; writes and runs an executable |
| `packages/tddy-coder/tests/claude_headless_from_spec_acceptance.rs` | writes and runs an executable |
| `packages/tddy-coder/tests/headless_cursor_codex_from_spec_acceptance.rs` | spawns a child process; runs git; writes and runs an executable |
| `packages/tddy-coder/tests/presenter_integration.rs` | spawns a child process; runs git |
| `packages/tddy-coder/tests/prompt_slash_skills_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-coder/tests/prompt_slash_skills_lower.rs` | spawns a child process; runs git |
| `packages/tddy-coder/tests/remote_bootstrap_acceptance.rs` | writes and runs an executable |
| `packages/tddy-coder/tests/spec_backend_build.rs` | writes and runs an executable |
| `packages/tddy-coder/tests/spec_headless_backend.rs` | spawns a child process; runs git; writes and runs an executable |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
