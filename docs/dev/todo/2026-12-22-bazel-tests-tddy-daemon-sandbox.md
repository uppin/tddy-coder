# 2026-12-22 — Bazel: `tddy-daemon-sandbox` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-daemon-sandbox` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-daemon-sandbox`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-daemon-sandbox/tests/action_sandbox_acceptance.rs` | runs a workspace binary; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/declared_tools_workspace_jail_acceptance.rs` | spawns a child process; needs a sandbox; writes and runs an executable |
| `packages/tddy-daemon-sandbox/tests/hermetic_build_action_acceptance.rs` | needs a sandbox; writes and runs an executable |
| `packages/tddy-daemon-sandbox/tests/jail_main_recording.rs` | spawns a child process |
| `packages/tddy-daemon-sandbox/tests/sandbox_app_dependency_reverses.rs` | spawns a child process; reads sibling packages |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_inspect.rs` | spawns a child process; runs a workspace binary; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_spawn_smoke.rs` | runs a workspace binary; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/sandbox_runner_stdio_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-daemon-sandbox/tests/sandbox_session_stdio_acceptance.rs` | runs a workspace binary; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/sandbox_stdio_seatbelt_acceptance.rs` | runs a workspace binary; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/tool_egress_allowlist_acceptance.rs` | spawns a child process; needs a sandbox |
| `packages/tddy-daemon-sandbox/tests/workspace_tool_sandbox_plan_unit.rs` | needs a sandbox |
| `packages/tddy-daemon-sandbox/src (unit tests)` | uses excluded crate tddy-tools |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests, PR #1308))
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
