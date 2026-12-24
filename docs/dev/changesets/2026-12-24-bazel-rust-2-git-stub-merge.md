# 2026-12-24 — `tddy-git-stub`: merges, rebases and stashes; ports and fixed 7-test real-git interop set; strict guard with `host_git_until` removed

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 16/19 (`git-stub-merge`, #1325, stack `git-seam`, top node 7 of 7, on `feature/bazel-rust-2/restructuring-tests`)
**Snapshot mode:** full

## Summary

Completed `tddy-git-stub`'s merge-family contract (`merge`, `merge-tree --write-tree`, `rebase`, `stash`), removed every remaining `host_git_until` marker across the workspace, moved the hook/SSH/pack/HTTPS harness-dependent tests onto injectable production ports while isolating the 7 genuine real-git wire/SSH/askpass/pack interop tests into dedicated `real_git_interop.rs` files, deleted `host_git_until`, enabled the strict `host_git_marker_guard`, and dropped Bazel's temporary `--test-threads=1` serialization workaround from `bazel/rust.bzl`.

## Technical changes

- **`packages/tddy-git-stub`**:
  - Implemented `merge` (fast-forward, `--no-ff`, `--ff-only`, 3-way merge with git conflict markers and `MERGE_HEAD`/`MERGE_MSG`/`MERGE_MODE`, `--abort`, `--continue`, `--quit`), `merge-tree --write-tree`, `rebase` (`--onto`, conflict stop, `--abort`, `--continue`, `--skip`, `--show-current-patch`), and `stash` (`push -u -m`, `list`, `apply`, `drop`, `pop`, `show`, `clear`) in `src/merges.rs`, `src/merges/{rebase,stash,treemerge}.rs`, and `src/unmerged.rs`.
  - Added `push --force-with-lease` (`src/remotes.rs`), checkout remote-tracking DWIM (`src/commands/checkout.rs`), index lock enforcement (`src/index.rs`), `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<i>` / `GIT_CONFIG_VALUE_<i>` support (`src/config.rs`, `src/lib.rs`, with 3 unit tests), and fixed a `side_content` bug in `src/diffs/apply.rs` where pure-insertion spans (`span.start == span.end`) were skipped during add/add rebase conflict merging.
  - Added golden conformance (`tests/merge_conformance.rs`, `tests/scenarios/merges.txt`, `tests/golden/merges.out`) plus an in-process add/add rebase conflict regression test.
- **Injectable production ports replacing test hooks, live `sshd`, real-time sleeps, and real pack servers**:
  - `WorktreeCut` (`packages/tddy-session-split/src/worktree_cut.rs`) wired through `WorkspacePlacement::CutLocal`, `cli_session_worktree.rs`, `HostInstalls`, `LaunchSessions`, and `DaemonSessionHost::with_worktree_cut`.
  - `ProjectCloner` (`packages/tddy-agent-launch/src/project_cloner.rs`) wired in `svc_ensure_project_available_for_start.rs` and `DaemonSessionHost::with_project_cloner`.
  - `StartClock` / `RuntimeStartClock` + `StartDeadline::on_clock` (`packages/tddy-agent-launch/src/start_deadline.rs`, `svc_start_session_core.rs`) wired via `DaemonSessionHost::with_start_clock`, migrating `session_start_deadline_acceptance.rs` onto `ManualStartClock` with zero real-time waits.
  - `SessionGitOpRunner` + `push_credential_wiring` (`packages/tddy-worktree-service/src/session_git_ops.rs`, `run.rs`) wired through `ProjectHomePort::run_git_op` (`tddy-tool-engine`, `tddy-daemon-rpc`) and `DaemonSessionHost::with_session_git_op_runner`.
  - `PackSpawner` / `RealPackSpawner` + `GitChildRelay::from_streamed` (`packages/tddy-worktree-service/src/remote_git_service{,.rs,/child_relay.rs}`), enabling `remote_git_livekit_acceptance.rs` and `remote_git_ssh_serve_acceptance.rs` to exercise the real `tddy-remote-git-repo` binary, Connect-HTTP, and LiveKit without host `git`.
  - `RemoteUrlResolver` / `DaemonRemoteUrl` + `sync::run_with_remote` (`packages/tddy-session-sync/src/sync{,.rs,/git.rs}`), enabling `session_sync_livekit_acceptance.rs` to run on local stub repos.
  - Wired builder methods in `packages/tddy-session-lifecycle/src/connection_service/svc_host_builders/svc_git_port_builders.rs`.
- **Fixed 7-test `REAL_GIT_INTEROP_TESTS` set & strict guard**:
  - Deleted `host_git_until` from `packages/tddy-workspace-bins/src/git_stub.rs` and `packages/tddy-testing-commons/src/git_stub.rs`.
  - Isolated the 7 genuine real-git interop tests into `packages/tddy-agent-launch/tests/real_git_interop.rs` (2 tests) and `packages/tddy-worktree-service/tests/real_git_interop.rs` (5 tests) behind `real_git_interop(<name>)`.
  - Strict guard (`packages/tddy-testing-commons/tests/host_git_marker_guard.rs`) enforces zero direct `Command::new("git")`, zero `host_git_until(` markers, and exact 1-to-1 lock on `REAL_GIT_INTEROP_TESTS`.
- **Bazel macro & acceptance list**:
  - Dropped temporary `serial_args = ["--test-threads=1"]` (`FIXME(#bazel-rust-2 git-stub-merge)`) from `bazel/rust.bzl` now that no marker mutates `TDDY_GIT_BIN` beside unmarked tests in the same binary.
  - Added `bazel/acceptance/git-stub-merge.txt` (`//packages/tddy-git-stub:test-merge_conformance`, `//packages/tddy-testing-commons:test-git_stub`).
- **Skill & permanent docs**: updated Lesson 62 in `.agents/skills/migration-to-bazel/SKILL.md`, [`docs/ft/build/bazel.md`](../../ft/build/bazel.md), [`docs/dev/guides/bazel.md`](../guides/bazel.md), and added `## Git in tests: always tddy-git-stub` in [`docs/dev/guides/testing.md`](../guides/testing.md).

## Backlog reconciliation

- **Resolved and deleted (`docs/dev/todo/`):**
  - `2026-12-22-git-stub-host-git-markers.md` — all marker waves (`git-stub-remotes`, `git-stub-diff`, `git-stub-merge`) are closed, `host_git_until` is deleted, and the strict guard passes.
  - `2026-12-24-git-stub-merge-real-git-subjects.md` — all 49 formerly marked tests settled (42 migrated onto production ports + `tddy-git-stub`; 7 isolated into the fixed `REAL_GIT_INTEROP_TESTS` set in `real_git_interop.rs`).
- **Added (`docs/dev/todo/` & `packages/tddy-git-stub/docs/code-issues/`):**
  - `2026-12-24-tddy-git-stub-oversized-modules.md` + 6 `oversized-file-*.md` records in `packages/tddy-git-stub/docs/code-issues/` — defers decomposition of `diffs/apply.rs` (`1110 → 1122`), `diffs/diff.rs` (`1088 → 1406`), `remotes.rs` (`1147 → 1234`) (shared with parent PRs `#1321`/`#1323`), plus `merges.rs` (`0 → 661`), `merges/rebase.rs` (`0 → 546`), `merges/stash.rs` (`0 → 519`) to one post-stack `/code-restructuring` pass via `tddy-tools restructure` once `git-seam` lands.
- **Top-node (`K = N`) stack backlog delta sweep (`origin/master..HEAD`):**
  - `2026-12-22-bazel-tests-tddy-git-clone.md` — already deleted in `#1324`.
  - `2026-12-22-bazel-tests-tddy-git.md` — marked resolved in `#1321` (parent-owned, left untouched here).
  - `2026-12-22-bazel-tests-tddy-session-worktree.md` — 3 remaining Bazel exclusions (`branch_base_sync_acceptance`, `branch_worktree_intent_acceptance`, `unified_chain_base_resolution`); left for follow-up (`#1325` boundaries forbid moving crates onto Bazel).
  - `2026-12-22-bazel-tests-tddy-code-restructuring.md` — 58 live `rust-analyzer` suites; left (needs hermetic `rust-analyzer`).
  - `2026-12-23-git-stub-diff-placement-fuzz.md` — correctness-neutral repeated-line hunk placement; left.
  - `2026-12-24-bazel-linux-sandbox-gaps.md` — 8 Linux-only / `linux-sandbox` targets surfaced in `#1324`; left for dedicated Linux Bazel follow-up PRs.
- **Code issues reconciled (`packages/tddy-agent-launch/docs/code-issues/`):**
  - `oversized-file-cli-session-worktree.md`: measured `658 → 650` (shrank by 8 lines; stays open).
  - `oversized-file-opencode-cli-spawn.md`: measured `559 → 559` (0 net growth; stays open).

## File length gate (production lines before `#[cfg(test)]`)

- `packages/tddy-agent-launch/src/cli_session_worktree.rs`: `658 → 650` (alert only; did not grow)
- `packages/tddy-agent-launch/src/opencode_cli_spawn.rs`: `559 → 559` (alert only; did not grow)
- `packages/tddy-git-stub/src/diffs/apply.rs`: `1110 → 1122` (deferred — shared with parent PR `#1323`)
- `packages/tddy-git-stub/src/diffs/diff.rs`: `1088 → 1406` (deferred — shared with parent PR `#1323`)
- `packages/tddy-git-stub/src/remotes.rs`: `1147 → 1234` (deferred — shared with parent PR `#1321`)
- `packages/tddy-git-stub/src/merges.rs`: `0 → 661`, `merges/rebase.rs`: `0 → 546`, `merges/stash.rs`: `0 → 519` (deferred to post-stack `tddy-tools restructure` pass; recorded in `docs/dev/todo/2026-12-24-tddy-git-stub-oversized-modules.md`)

## Verification

- **Official Bazel acceptance gate:**
  - `scripts/bazel-acceptance.sh bazel/acceptance/git-stub-merge.txt` — exit 0 (`2/2` targets passed via `/usr/local/bin/bazelisk` under nix-free `CLEAN_PATH`).
  - `scripts/bazel-acceptance.sh bazel/acceptance/restructuring-tests.txt` — exit 0 (`18/18` targets passed without `--test-threads=1`).
  - Parallel-thread stress check after dropping `serial_args`: `bazelisk test --nocache_test_results --runs_per_test=10` on `//packages/tddy-git-stub:test-merge_conformance`, `//packages/tddy-testing-commons:test-git_stub`, and `//packages/tddy-spawn:test-worker_concurrency_acceptance` — `30/30` passed, 0 flakes.
- **Scoped Cargo gates (on `tddy-git-stub`):**
  - `./dev cargo fmt --all --check`: 0 diffs.
  - `./dev cargo clippy -p tddy-git-stub -p tddy-git-exec -p tddy-workspace-bins -p tddy-testing-commons -p tddy-worktree-service -p tddy-tool-engine -p tddy-session-split -p tddy-agent-launch -p tddy-session-lifecycle -p tddy-daemon-rpc -p tddy-session-sync --tests -- -D warnings` + `-p tddy-daemon --test session_agent_remote_acceptance`: 0 warnings.
  - `tddy-git-stub`: 127/127 passed (51 unit + all conformance, refusal, never_spawns).
  - `tddy-testing-commons`: `git_stub` 12/12 passed, `host_git_marker_guard` 4/4 passed + negative control verified (planted `Command::new("git")` in `clone_helper.rs` → guard exited 101 naming the file → restored → 4/4 passed).
  - Migrated suites verified on `tddy-git-stub`: `base_freshness_acceptance` (3/3), `project_home_git_tools_acceptance` (9/9), `async_start_acceptance` (9/9), `session_list_starts_acceptance` (8/8), `start_cancel_acceptance` (5/5), `session_start_deadline_acceptance` (3/3 on `ManualStartClock`), `remote_git_ssh_serve_acceptance` (1/1), `remote_git_livekit_acceptance` (8/8), `tddy-session-sync` (57/57), `session_sync_livekit_acceptance` (6/6), `session_agent_remote_acceptance::provisions_the_project_on_a_daemon_that_has_never_seen_it` (1/1).
