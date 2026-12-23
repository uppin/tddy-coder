# 2026-12-22 — Bazel: `tddy-agent-launch` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 18/19 (`feature/bazel-rust-2/agent-launch`, PR #1316) — build(bazel): build coder, agent-launch, session-driver and their peers with Bazel

## Why it was deferred

`tddy-agent-launch` builds under Bazel and its other tests run there. I ran each planned exclusion (skill lesson 34): 17 of 26 pass as they are. `transcript_follower_acceptance` passes with `test_data` for `tddy-coding-agent-specs`' fixture. cargo still runs every one of them (`./test -p tddy-agent-launch`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs` | starts `tmux` (`tmux is installed on this host (""): No such file or directory`) |
| `packages/tddy-agent-launch/tests/target_agent_tab_acceptance.rs` | starts `tmux` (through `tddy-testing-commons`' remote target) |
| `packages/tddy-agent-launch/tests/target_shell_tab_acceptance.rs` | starts `tmux` (`remote_target.rs`: `tmux runs: No such file or directory`) |
| `packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs` | needs the host's `sshd`, `ssh-keygen` and `ssh-agent`, and `tddy-askpass` and `tddy-tools` binaries from two packages (`tddy-askpass is not built`; a test finds its workspace binaries in one directory) |
| `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` | starts a real `sshd` and `git clone` over ssh: `kex_exchange_identification: Connection reset by peer` |
| `packages/tddy-agent-launch/tests/local_own_session_ssh_key.rs` | `tddy-askpass is not built`; also host `sshd` |
| `packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs` | `tddy-askpass is not built`; also host `sshd` |
| `packages/tddy-agent-launch/tests/session_git_identity.rs` | reads `tddy-daemon-livekit`'s `src/session_room.rs` at run time through `../tddy-daemon-livekit`, a crate that is not on Bazel (no sources in the runfiles) |
| `packages/tddy-agent-launch/tests/host_launch_delivery_acceptance.rs` | `send`'s answer is not one JSON line (`expected `,` or `}`, column 111`); the same failure as `tddy-host-roster`'s shim test, in and outside the test sandbox |

`bazel/acceptance/agent-launch.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **host `tmux`** — the host's `tmux` inside the test (`test_run_env` with its directory on `PATH`, as for the qemu tests of `#bazel-rust-2` 14/19: an operator call that makes the result depend on the installed tool) or a tmux a Bazel rule fetches and hands over as `data`. The same operator decision as `qemu-img`; sampled: not measured here.
- **host `sshd` / ssh tools plus several binaries** — the host's ssh tools (`PATH`, an operator call) and a `test_bins` that can name binaries of more than one package: the macro sets `TDDY_WORKSPACE_BIN_DIR` for one package only, so `tddy-askpass`, `tddy-tools` and `tddy-remote-git-repo` need a directory holding all of them (a Bazel `genrule` or `pkg_files` collecting them), and `tddy-tools-cli` on Bazel.
- **`session_git_identity`** — comes back with `tddy-daemon-livekit` (lesson 38): its `-cargo-files` as `test_data`.
- **`send` answer** — as for `tddy-host-roster`.
