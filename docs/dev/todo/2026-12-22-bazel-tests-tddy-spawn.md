# 2026-12-22 — Bazel: `tddy-spawn` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-spawn` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-spawn`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-spawn/tests/agent_def_spawn_argv_unit.rs` | writes and runs an executable |
| `packages/tddy-spawn/tests/brokered_user_runner.rs` | spawns a child process |
| `packages/tddy-spawn/tests/child_exit_acceptance.rs` | writes and runs an executable |
| `packages/tddy-spawn/tests/clone_privilege_acceptance.rs` | spawns a child process |
| `packages/tddy-spawn/tests/clone_progress_acceptance.rs` | spawns a child process; runs git; writes and runs an executable |
| `packages/tddy-spawn/tests/os_user_shell.rs` | spawns a child process |
| `packages/tddy-spawn/tests/os_user_shell_through_a_supervisor.rs` | needs a sandbox; writes and runs an executable |
| `packages/tddy-spawn/tests/pre_exec_safety.rs` | reads sibling packages |
| `packages/tddy-spawn/tests/provider_route_file.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-spawn/tests/session_git_environment.rs` | writes and runs an executable |
| `packages/tddy-spawn/tests/spawn_session_id_uuid_v7.rs` | reads sibling packages |
| `packages/tddy-spawn/tests/supervised_clone_plan.rs` | runs git |
| `packages/tddy-spawn/tests/usage_context_spawn.rs` | writes and runs an executable |
| `packages/tddy-spawn/tests/worker_concurrency_acceptance.rs` | spawns a child process; runs git; writes and runs an executable |
| `packages/tddy-spawn/src (unit tests)` | uses excluded crate tddy-coder |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **needs a sandbox** — the test builds its own sandbox (seatbelt / namespaces): run it with `no-sandbox` (the `test_tags` of `#bazel-rust-2` 5/19 (process-tests, PR #1308))
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
