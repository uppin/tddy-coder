# 2026-12-22 — Bazel: `tddy-worktree-service` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-worktree-service` builds under Bazel. Every integration test runs but six, and the in-crate tests have no `-unit` target (`unit_tests = False`). Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-worktree-service`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-worktree-service/tests/branch_owner_unit.rs` | `error[E0433]`: `tddy_session_lifecycle` is not on Bazel |
| `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` | `tddy_livekit` / `tddy_livekit_testkit` / `tddy_daemon_livekit` are not on Bazel (and the test needs docker) |
| `packages/tddy-worktree-service/tests/remote_git_relay_acceptance.rs` | `tddy_livekit` and `tddy_session_lifecycle` are not on Bazel |
| `packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs` | `upload-pack over RemoteShell must advertise the target repo; got ""` — the test serves a repository through git's remote protocol (`upload-pack`), which the stub git does not implement (it exits 2 with a refusal; the empty advertisement is that refusal reaching the client — not confirmed line by line) |
| `packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs` | `tmux runs: No such file or directory` — `tddy-testing-commons`' `remote_target` starts `tmux`, which is not on the sandbox's `PATH` |
| `packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs` | the same: `tmux` |
| `packages/tddy-worktree-service/src (unit tests)` | import `tddy-livekit` as a dev-dependency, which is not on Bazel — no `tddy-worktree-service-unit` target |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **uses excluded crates `tddy-livekit`, `tddy-daemon-livekit`, `tddy-livekit-testkit`, `tddy-session-lifecycle`** — come back with those crates (skill lesson 38); a docker-needing test stays on cargo until Bazel has a docker mechanism
- **the stub git has no `upload-pack`** — `#bazel-rust-2` 11/19 (git-stub-remotes) implements the remote protocol; drop the test from `excluded_tests` there
- **`tmux` is a host tool** — a hermetic tmux (a pinned release as `data`, `PATH` in `test_run_env`) or a stub tmux crate in the style of `tddy-git-stub`; the mechanism is `#bazel-rust-2` 5/19 (process-tests)
