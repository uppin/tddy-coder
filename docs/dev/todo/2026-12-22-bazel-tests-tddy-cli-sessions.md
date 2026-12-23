# 2026-12-22 — Bazel: `tddy-cli-sessions` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-cli-sessions` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 4 of 9 pass as they are. cargo still runs every one of them (`./test -p tddy-cli-sessions`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-cli-sessions/tests/tmux_agent_end.rs` | starts `tmux` (`tmux runs: No such file or directory`), a host tool the sandbox's `PATH` does not have |
| `packages/tddy-cli-sessions/tests/tmux_clipboard.rs` | starts `tmux` (`tmux runs: No such file or directory`), a host tool the sandbox's `PATH` does not have |
| `packages/tddy-cli-sessions/tests/tmux_mouse.rs` | starts `tmux` (`tmux runs: No such file or directory`), a host tool the sandbox's `PATH` does not have |
| `packages/tddy-cli-sessions/tests/tmux_pane_start_and_kill.rs` | starts `tmux` (`tmux runs: No such file or directory`), a host tool the sandbox's `PATH` does not have |
| `packages/tddy-cli-sessions/tests/tmux_reattach.rs` | starts `tmux` (`tmux runs: No such file or directory`), a host tool the sandbox's `PATH` does not have |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **host `tmux`** — the host's `tmux` inside the test (`test_run_env` with its directory on `PATH`, as for the qemu tests of `#bazel-rust-2` 14/19: an operator call that makes the result depend on the installed tool) or a tmux a Bazel rule fetches and hands over as `data`. The same operator decision as `qemu-img`; sampled: not measured here.
