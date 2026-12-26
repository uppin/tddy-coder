# 2026-12-22 — Bazel: `tddy-worktree-service` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-worktree-service` builds under Bazel. Every integration test runs but two (the `tmux` files run under `--config=host-tools`, `#bazel-only-rust` 2/16); the in-crate tests run (`#bazel-rust-3` 1/10 put `tddy-livekit` on Bazel and re-enabled the `-unit` target). Each file below was run under Bazel and failed for the reason given (skill lesson 34); cargo still runs every one of them (`./test -p tddy-worktree-service`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-worktree-service/tests/real_git_interop.rs` | `error[E0433]`: `tddy_livekit_testkit` is not a dev dependency of the crate's Bazel target, so `:all` failed to build on master; and the test is non-hermetic by its own header — host `git`, a LiveKit server (`LIVEKIT_TESTKIT_WS_URL` or Docker) and the real `tddy-remote-git-repo` binary |
| `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` | `tddy_daemon_livekit` is not on Bazel (and the test needs docker; `tddy-livekit` and `tddy-livekit-testkit` are, as of `#bazel-rust-3` 1/10) |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- `branch_owner_unit.rs` and `remote_git_relay_acceptance.rs` came back with `tddy-session-lifecycle` (`#bazel-rust-3` 5/10, skill lesson 38)
- **a docker-needing test** (`remote_git_livekit_acceptance.rs`, `real_git_interop.rs`) stays on cargo until Bazel has a docker mechanism
