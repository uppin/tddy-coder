# 2026-12-22 — Bazel: `tddy-worktree-service` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 9/19 (`feature/bazel-rust-2/daemon-kernel`, PR #1311) — build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

## Why it was deferred

`tddy-worktree-service` builds under Bazel, but these tests do not run there yet. The list was screened by grep when the node was
planned; the node's implementer runs each one before keeping it here (skill lesson 34). cargo still runs every one of
them (`./test -p tddy-worktree-service`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-worktree-service/tests/base_freshness_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/branch_owner_unit.rs` | uses excluded crate tddy-session-lifecycle |
| `packages/tddy-worktree-service/tests/cut_base_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` | spawns a child process; runs git; needs docker; uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit; uses excluded crate tddy-livekit-testkit |
| `packages/tddy-worktree-service/tests/remote_git_relay_acceptance.rs` | spawns a child process; runs git; uses excluded crate tddy-livekit; uses excluded crate tddy-session-lifecycle |
| `packages/tddy-worktree-service/tests/remote_git_service_acceptance.rs` | reads sibling packages |
| `packages/tddy-worktree-service/tests/remote_git_ssh_clone_acceptance.rs` | runs git |
| `packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs` | runs git |
| `packages/tddy-worktree-service/tests/remote_pack_over_shell_acceptance.rs` | runs git |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_acceptance.rs` | spawns a child process; runs git; reads sibling packages |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_rpc_acceptance.rs` | spawns a child process; runs git; reads sibling packages; uses excluded crate tddy-livekit |
| `packages/tddy-worktree-service/tests/stream_worktree_stats_rpc.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs` | spawns a child process; runs git; writes and runs an executable |
| `packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktree_files_rpc.rs` | spawns a child process; runs git; reads sibling packages |
| `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktree_loss.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktree_session_actions_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktree_sync_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktrees_acceptance.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/tests/worktrees_rpc.rs` | spawns a child process; runs git |
| `packages/tddy-worktree-service/src (unit tests)` | uses excluded crate tddy-livekit |

`bazel/acceptance/daemon-kernel.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **spawns a child process** — give the test its child as a Bazel `data` dependency (or a hermetic tool) and resolve it from runfiles; many pass in the sandbox as they are (skill lesson 34) — try first; the mechanism is `#bazel-rust-2` 5/19 (process-tests, PR #1308)
- **runs git** — the stub git (operator decision 2026-12-22): every test runs `tddy-git-stub` from `#bazel-rust-2` 8/19 (git-stub-local) on; remotes `#bazel-rust-2` 11/19 (git-stub-remotes), diffs `#bazel-rust-2` 13/19 (git-stub-diff), merges `#bazel-rust-2` 16/19 (git-stub-merge); drop the `excluded` line once the test passes on the stub
- **uses excluded crate X** — comes back by itself when X is on Bazel: the node that moves X re-enables it (skill lesson 38)
- **needs docker** — a container runtime is not available to Bazel tests; keep on cargo or tag `requires-network`/`no-sandbox` with a docker check
- **reads sibling packages** — the sibling's `-cargo-files` filegroup as `test_data` (`#bazel-rust-2` 1/19 (sibling-sources, PR #1306))
- **writes and runs an executable** — the darwin sandbox may not let a test run a file it wrote into `TEST_TMPDIR` (skill lesson 31): check the stub in as `data`, or `no-sandbox`
