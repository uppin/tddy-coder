# 2026-12-22 — Bazel: `tddy-session-lifecycle` tests left out of the hermetic Bazel run

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 5/12 (`feature/bazel-rust-3/session-lifecycle`, PR #1343) — build tddy-session-lifecycle with Bazel

## Why it was deferred

Every file was run under Bazel once (Lesson 34), then once more with the host tools taken off the test's `PATH`
(`--test_env=PATH=<a copy of /usr/bin without tmux, ssh, ssh-keygen, ssh-agent, ssh-add, rg>`), so each row below names
the cause it actually failed for. cargo still runs every test (`./test -p tddy-session-lifecycle`, CI).

### Excluded (`excluded_tests`)

| Test | Why it is left out |
|---|---|
| `packages/tddy-session-lifecycle/tests/session_room_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-session-lifecycle/whole/tools-cli-tests/tests/session_sync_livekit_acceptance.rs` | starts a LiveKit server Docker container via `testcontainers` (`LiveKitTestkit::start()`), outside Bazel's hermetic sandbox (operator decision 2026-12-23) |
| `packages/tddy-session-lifecycle/tests/ssh_exec_start_acceptance.rs` | starts a session on the SSH host alias `buildbox` and never stubs it: it needs a real host by that name (`ssh: Could not resolve hostname buildbox`), inside or outside Bazel |

### Non-hermetic (`nonhermetic_tests`, tag `host-tools`)

Built by `scripts/bazel-acceptance.sh`, run with `bazel test --config=host-tools <label>` (the host's `PATH` forwarded).
They pass that way on Linux, and also inside the sandbox there, because `/usr/bin` is on the default test `PATH`. On macOS
`tmux` lives in `/opt/homebrew/bin`, which is not.

| Test | Host tool |
|---|---|
| `packages/tddy-session-lifecycle/tests/claude_cli_tmux_reattach_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/claude_cli_tmux_session_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/cli_harness_tmux_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/close_session.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/coder_target_session_acceptance.rs` | `tmux` (on the target, which is this host) |
| `packages/tddy-session-lifecycle/tests/delete_session.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/primary_checkout_claim_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/refused_delete_keeps_the_session_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/resume_tab_roster_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/shutdown_terminations.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/tab_roster_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/tmux_new_session_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/tmux_tabs_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/tmux_wrapped_tab_acceptance.rs` | `tmux` |
| `packages/tddy-session-lifecycle/tests/yaml_only_agent_acceptance.rs` | `tmux` (one case: a managed start in tmux) |
| `packages/tddy-session-lifecycle/whole/tools-cli-tests/tests/cli_spec_features_acceptance.rs` | `tmux` (one case: a tmux start) |
| `packages/tddy-session-lifecycle/tests/close_target_session.rs` | `ssh` (the os-user target's ssh config) |
| `packages/tddy-session-lifecycle/tests/derived_host_start_acceptance.rs` | `ssh` |
| `packages/tddy-session-lifecycle/tests/host_launch_one_call_start_acceptance.rs` | `ssh` |
| `packages/tddy-session-lifecycle/tests/orchestrator_target_start_acceptance.rs` | `ssh` |
| `packages/tddy-session-lifecycle/tests/remote_hooks_session_acceptance.rs` | `ssh` |
| `packages/tddy-session-lifecycle/tests/remote_target_session_acceptance.rs` | `ssh` |
| `packages/tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` | `ssh-keygen` |

`bazel/acceptance/session-lifecycle.txt` lists the excluded files as `excluded` with this TODO, and the non-hermetic ones as
`nonhermetic-test host-tools`.

## What would close it

- **LiveKit Docker container tests**: per-test `test_tags` (`["requires-network", "no-sandbox"]`) with Docker /
  `LIVEKIT_TESTKIT_WS_URL`, or an in-process LiveKit signalling double.
- **`ssh_exec_start_acceptance`**: an SSH stub for the `buildbox` alias (the `ssh` the remote shell runs, found through the
  test's own `PATH`), as `tddy-testing-commons`' remote target does for the os-user target.
- **Host tools**: `tmux`, `ssh` and `ssh-keygen` delivered by Bazel (a prebuilt `tmux` and OpenSSH client from the hermetic
  Linux sysroot of `#1369`, and a macOS counterpart), after which these files move back to plain `test` targets.
