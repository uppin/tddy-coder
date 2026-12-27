# 2026-12-22 — Bazel: `tddy-session-lifecycle`'s host-tool suites wait for Bazel-delivered `tmux` and OpenSSH

**Category:** Future enhancement
**Source:** `#bazel-rust-3` 5/12 (`feature/bazel-rust-3/session-lifecycle`, PR #1343) — build tddy-session-lifecycle with Bazel

## Where it stands

No file of `tddy-session-lifecycle` is left out of Bazel: every one is a target, and the files below are
`nonhermetic` `host-tools` targets that run with `bazel test --config=host-tools <label>` (the host's `PATH`
forwarded). They pass that way on Linux, and also inside the sandbox there, because `/usr/bin` is on the default
test `PATH`. On macOS `tmux` lives in `/opt/homebrew/bin`, which is not. CI is `ubuntu-24.04`, so a CI run has not
exercised them (see [the capability run entry](2026-12-26-the-capability-tests-have-not-run-on-ci.md)). The two
LiveKit-container files of the original record became `livekit` targets (`#bazel-only-rust` 13/16, PR #1410) and
run against one shared server.

| Test | Host tool |
|---|---|
| `tests/claude_cli_tmux_reattach_acceptance.rs` | `tmux` |
| `tests/claude_cli_tmux_session_acceptance.rs` | `tmux` |
| `tests/cli_harness_tmux_acceptance.rs` | `tmux` |
| `tests/close_session.rs` | `tmux` |
| `tests/coder_target_session_acceptance.rs` | `tmux` (on the target, which is this host) |
| `tests/delete_session.rs` | `tmux` |
| `tests/primary_checkout_claim_acceptance.rs` | `tmux` |
| `tests/refused_delete_keeps_the_session_acceptance.rs` | `tmux` |
| `tests/resume_tab_roster_acceptance.rs` | `tmux` |
| `tests/shutdown_terminations.rs` | `tmux` |
| `tests/tab_roster_acceptance.rs` | `tmux` |
| `tests/tmux_new_session_acceptance.rs` | `tmux` |
| `tests/tmux_tabs_acceptance.rs` | `tmux` |
| `tests/tmux_wrapped_tab_acceptance.rs` | `tmux` |
| `tests/yaml_only_agent_acceptance.rs` | `tmux` (one case: a managed start in tmux) |
| `whole/tools-cli-tests/tests/cli_spec_features_acceptance.rs` | `tmux` (one case: a tmux start) |
| `tests/close_target_session.rs` | `ssh` (the os-user target's ssh config) |
| `tests/derived_host_start_acceptance.rs` | `ssh` |
| `tests/host_launch_one_call_start_acceptance.rs` | `ssh` |
| `tests/orchestrator_target_start_acceptance.rs` | `ssh` |
| `tests/remote_hooks_session_acceptance.rs` | `ssh` |
| `tests/remote_target_session_acceptance.rs` | `ssh` |
| `tests/target_git_key_session_acceptance.rs` | `ssh-keygen` |
| `tests/ssh_exec_start_acceptance.rs` | `tmux`, `ssh-keygen` (its stand-in target machine) |

`bazel/acceptance/session-lifecycle.txt` lists the non-hermetic ones as `nonhermetic-test host-tools`.

## What would close it

- **Host tools**: `tmux`, `ssh` and `ssh-keygen` delivered by Bazel (a prebuilt `tmux` and OpenSSH client from the
  hermetic Linux sysroot of `#1369`, and a macOS counterpart), after which these files move back to plain `test`
  targets and the macOS `PATH` gap goes with them.
