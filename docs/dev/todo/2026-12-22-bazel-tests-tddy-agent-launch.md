# 2026-12-22 — Bazel: `tddy-agent-launch` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-agent-launch` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-agent-launch`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-agent-launch/tests/agent_env_allow_list.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-agent-launch/tests/agent_token_file_renewal.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-agent-launch/tests/daemon_tool_host_unit.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/host_launch_agent_path_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/host_launch_delivery_acceptance.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/host_launch_one_call_pty_acceptance.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/host_launch_one_call_script_acceptance.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/host_launch_worktree_overlay_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/local_own_session_ssh_key.rs` | spawns a child process; runs a workspace binary |
| `packages/tddy-agent-launch/tests/per_user_agent_resolve.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/per_user_tab_jail_resolve.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/remote_hook_log_tail_ends.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/session_git_identity.rs` | reads sibling packages |
| `packages/tddy-agent-launch/tests/session_pointer_sweep.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/target_agent_git_ssh_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/target_back_channel_shell_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs` | spawns a child process; runs a workspace binary; writes and runs an executable |
| `packages/tddy-agent-launch/tests/target_git_key_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs` | spawns a child process; writes and runs an executable |
| `packages/tddy-agent-launch/tests/target_trust_acceptance.rs` | writes and runs an executable |
| `packages/tddy-agent-launch/tests/termination_capture.rs` | spawns a child process |
| `packages/tddy-agent-launch/tests/transcript_follower_acceptance.rs` | reads sibling packages |
| `packages/tddy-agent-launch/tests/user_session_spawn_guard.rs` | spawns a child process |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs a workspace binary** — `test_bins` from `#bazel-rust-2` 4/19 (test-bins): the binary as `data`, `CARGO_BIN_EXE_*` / `TDDY_WORKSPACE_BIN_DIR` pointing into the runfiles
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
