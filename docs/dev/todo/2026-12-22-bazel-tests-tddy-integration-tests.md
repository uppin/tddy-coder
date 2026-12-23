# 2026-12-22 — Bazel: `tddy-integration-tests` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 17/19 (`feature/bazel-rust-2/session-crates`, PR #1315) — build(bazel): build daemon-sandbox, session-activity and the other session crates with Bazel

## Why it was deferred

`tddy-integration-tests` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 6 of 45 pass as they are. 41 of the 45 run: the 39 that waited for `tddy-coder` came back when it moved (`dev_deps`, `test_bins` for `tddy-acp-stub`), and `workflow_goal_conditions_acceptance` runs with `test_compile_data`: the ones that do not reach `tests/common/mod.rs`. `workflow_goal_conditions_acceptance` runs with `test_compile_data`, the sibling sources it reads with a relative `include_str!`. cargo still runs every one of them (`./test -p tddy-integration-tests`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-integration-tests/tests/chain_pr_base_acceptance.rs` | calls the host's `git` directly through a helper (`init`, `fetch origin`), not the stub: failed 1 of 5 stress runs under load (`Unable to read current working directory`) |
| `packages/tddy-integration-tests/tests/session_chain_acceptance.rs` | calls the host's `git` directly through a helper: failed 3 of 5 stress runs (`cannot copy … templates/hooks`, `Invalid argument`) |
| `packages/tddy-integration-tests/tests/tddy_coder_acp_agent_acceptance.rs` | runs the `tddy-coder` binary (`workspace_bin("tddy-coder")`), which is `tddy-coder-cli`'s and not on Bazel yet (`tddy-coder not built`) |
| `packages/tddy-integration-tests/tests/worktree_acceptance.rs` | calls the host's `git` directly through a helper (`worktree add`, `fetch origin`): failed 3 of 5 stress runs |

`bazel/acceptance/session-crates.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **host `git` (three files)** — route the helper through the stub git (`tddy-git-exec`, `TDDY_GIT_BIN`) as the other tests do, then the remotes/diff/merge stubs of `#bazel-rust-2` 11/19, 13/19 and 16/19 as each needs them; drop the `excluded` line once it passes `--runs_per_test=20` on the stub.
- **`tddy_coder_acp_agent_acceptance`** — comes back with `tddy-coder-cli` (lesson 38): its binary as a `test_bins` entry.
