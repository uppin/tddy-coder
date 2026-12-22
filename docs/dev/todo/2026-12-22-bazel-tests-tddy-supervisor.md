# 2026-12-22 — Bazel: `tddy-supervisor` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 2/19 (`feature/bazel-rust-2/codegen`, PR #1307) — build(bazel): build tddy-service, tddy-supervisor and tddy-build with their protobuf build scripts

## Why it was deferred

`tddy-supervisor` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-supervisor`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-supervisor/tests/relayed_io.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/spawn_pty.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_authorization.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_cgroups.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_lifecycle.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_names_no_coding_agent.rs` | needs a sandbox |
| `packages/tddy-supervisor/tests/supervisor_relay.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_sandbox.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable; reads sibling packages |
| `packages/tddy-supervisor/tests/supervisor_service_environment.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_session_lifetime.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_socket_handoff.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_streamed_spawn.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |
| `packages/tddy-supervisor/tests/supervisor_user_sockets.rs` | spawns a child process; runs a workspace binary; needs a sandbox; writes and runs an executable |

`bazel/acceptance/codegen.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests))
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
