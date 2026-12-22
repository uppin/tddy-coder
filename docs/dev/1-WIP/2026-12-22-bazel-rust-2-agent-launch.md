# Changeset: Bazel for the Rust crates, streak 2 — build coder, agent-launch, session-driver and their peers with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — eight crates in four layers, the largest in-crate suite of the streak (agent-launch, 549 tests)
**Snapshot mode:** full
**PR**: [#1316](https://github.com/uppin/tddy-coder/pull/1316) · **Branch**: `feature/bazel-rust-2/agent-launch` · **Title**: `build(bazel): build coder, agent-launch, session-driver and their peers with Bazel (#bazel-rust-2 18/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-agent-launch-initial-discovery.md`](./2026-12-22-bazel-rust-2-agent-launch-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-cli-sessions`](../../../packages/tddy-cli-sessions/)
- [`tddy-coder`](../../../packages/tddy-coder/)
- [`tddy-demo-vm-service`](../../../packages/tddy-demo-vm-service/)
- [`tddy-host-roster`](../../../packages/tddy-host-roster/)
- [`tddy-demo`](../../../packages/tddy-demo/)
- [`tddy-session-split`](../../../packages/tddy-session-split/)
- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/)
- [`tddy-session-driver`](../../../packages/tddy-session-driver/)
- Bazel layer: `bazel/acceptance/agent-launch.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-agent-launch.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-agent-launch.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`cli-sessions`, `coder`, `demo-vm-service`, `host-roster`, then `demo` (bin-only), `session-split`, then `agent-launch`, then `session-driver` (lib + bin). After this node every crate not behind cmake, LiveKit or Tauri is on Bazel.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-cli-sessions/BUILD.bazel`
- `packages/tddy-coder/BUILD.bazel`
- `packages/tddy-demo-vm-service/BUILD.bazel`
- `packages/tddy-host-roster/BUILD.bazel`
- `packages/tddy-demo/BUILD.bazel`
- `packages/tddy-session-split/BUILD.bazel`
- `packages/tddy-agent-launch/BUILD.bazel`
- `packages/tddy-session-driver/BUILD.bazel`
- `bazel/acceptance/agent-launch.txt` — this node's acceptance list
- one TODO per crate with excluded tests (`docs/dev/todo/2026-12-22-bazel-tests-<crate>.md`)
- its crates' entries in `//:cargo-files-off-bazel` (removed) and in the satellite tests' `test_data` (added) — n1's rule
- the rows of its crates in the cause TODOs (`2026-12-22-bazel-*.md`)

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel` beyond re-enabling a test that this node's crates unblock (lesson 38)
- Macro changes only for the options listed under Responsibility, each its own commit with defaults that keep existing callers unchanged
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`) or what Responsibility names, each kept cargo-green with a cargo test
- No CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`
- No test that runs git, a workspace binary, a sandbox or docker unless it passes as is — the mechanisms are `#bazel-rust-2` n4 (binaries), n3–n16 (stub git) and n5 (processes), in other units; such tests are `excluded` with a TODO naming the node that closes them

## Placement

**Streak:** `#bazel-rust-2` — n18 of 19
**Unit:** stack `sibling-sources` — position 9 of 10 (n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · **n18** · n19)
**Base:** `feature/bazel-rust-2/session-crates` (n17)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n17 — its crates depend on these targets (a behaviour need: they must build first); n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n17 (#1315)` session-crates (`feature/bazel-rust-2/session-crates`) | Bazel targets for `tddy-daemon-sandbox`, `tddy-session-files`, `tddy-integration-tests`, `tddy-bsp`, `tddy-demo-runner`, `tddy-session-activity`, `tddy-session-agents`; macro: `lib = False` with no `bins` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/agent-launch.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 7 of 7
**Greenable independently:** once n17 (#1315) is green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n19
**Blocks:** none

The streak's dependency edges (`⇐` behaviour need, `←` surface only):

    n1 sibling-sources: —
    n2 codegen: ← n1 (surface)
    n3 git-seam: —
    n4 test-bins: —
    n5 process-tests: —
    n6 serde-order: —
    n7 service-clients: ⇐ n2  ← n1 (surface)
    n8 git-stub-local: ⇐ n3
    n9 daemon-kernel: ⇐ n7  ← n1 (surface)
    n10 workflow-recipes: ⇐ n7  ← n1, n2 (surface)
    n11 git-stub-remotes: ⇐ n8
    n12 sandbox-runner: ⇐ n9  ← n1 (surface)
    n13 git-stub-diff: ⇐ n11
    n14 vm-libs: ⇐ n12, n9, n2  ← n1 (surface)
    n15 restructuring-tests: ⇐ n4, n13
    n16 git-stub-merge: ⇐ n13  ← n8 (surface)
    n17 session-crates: ⇐ n14, n10, n12  ← n1 (surface)
    n18 agent-launch: ⇐ n17  ← n1 (surface)
    n19 zed-cmake: ⇐ n17, n12, n9, n2  ← n1 (surface)

Stacks: `sibling-sources` n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19 — waves 1 1 2 3 3 4 5 6 7 7; `git-seam` n3 · n4 · n8 · n11 · n13 · n15 · n16 — waves 1 1 2 3 4 5 5; standalone n5, n6. Streak order = the waves concatenated, blockers first (transitive dependents in brackets) — wave 1: n1 (9), n2 (8), n3 (5), n4 (1), n5 (0), n6 (0); wave 2: n7 (7), n8 (4); wave 3: n9 (5), n10 (3), n11 (3, after n10: its earliest dependency is later); wave 4: n12 (4), n13 (2); wave 5: n14 (3), n15 (0), n16 (0, after n15 for the same reason); wave 6: n17 (2); wave 7: n18 (0), n19 (0). The zed node is last, as the brief asked; the git stack ends on its last stub node, after which no test runs real git.
Flattening: n4 above n3, n8 above n4, n10 above n9, n12 above n10, n16 above n15, n19 above n18 only because a stack is a line — each pair could be greened in parallel.

## Scope

- [ ] Bazel targets for `tddy-cli-sessions`, `tddy-coder`, `tddy-demo-vm-service`, `tddy-host-roster`, `tddy-demo`, `tddy-session-split`, `tddy-agent-launch`, `tddy-session-driver` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/agent-launch.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n17: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-cli-sessions`](../../../packages/tddy-cli-sessions/) | lib | 93 | 15 | — | `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-fs`, `tddy-pty`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-spawn`, `tddy-stdio`, `tddy-task`, `tddy-terminal-rpc` | — |
| [`tddy-coder`](../../../packages/tddy-coder/) | lib | 122 | 22 | — | `tddy-acp`, `tddy-actions`, `tddy-bsp`, `tddy-build`, `tddy-build-buildroot`, `tddy-build-docker`, `tddy-build-qemu`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-coding-agent-specs`, `tddy-connectrpc`, `tddy-core`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-pty`, `tddy-rpc`, `tddy-service`, `tddy-session-catalog`, `tddy-stdio`, `tddy-task`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-tui`, `tddy-workflow-recipes` | — |
| [`tddy-demo-vm-service`](../../../packages/tddy-demo-vm-service/) | lib | 0 | 0 | — | `tddy-core`, `tddy-daemon-kernel`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-vm`, `tddy-workflow-recipes` | — |
| [`tddy-host-roster`](../../../packages/tddy-host-roster/) | lib | 9 | 11 | — | `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-host-service`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-task`, `tddy-worktree-service` | — |
| [`tddy-demo`](../../../packages/tddy-demo/) | bin-only · bin `tddy-demo` | 0 | 1 | — | `tddy-coder` | — |
| [`tddy-session-split`](../../../packages/tddy-session-split/) | lib | 58 | 4 | — | `tddy-cli-sessions`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-auth`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-git`, `tddy-github`, `tddy-host-service`, `tddy-projects`, `tddy-remote-shell`, `tddy-rpc`, `tddy-sandbox`, `tddy-semantic-index`, `tddy-service`, `tddy-session-activity`, `tddy-session-agents`, `tddy-session-files`, `tddy-spawn`, `tddy-task`, `tddy-worktree-service` | — |
| [`tddy-agent-launch`](../../../packages/tddy-agent-launch/) | lib | 549 | 56 | — | `tddy-accounts`, `tddy-actions`, `tddy-cli-sessions`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-credentials`, `tddy-daemon-auth`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-git`, `tddy-github`, `tddy-host-roster`, `tddy-host-service`, `tddy-limits`, `tddy-metrics`, `tddy-process-capture`, `tddy-projects`, `tddy-pty`, `tddy-remote-shell`, `tddy-rpc`, `tddy-sandbox`, `tddy-sandbox-recipes`, `tddy-sandbox-runner`, `tddy-semantic-index`, `tddy-service`, `tddy-session-activity`, `tddy-session-agents`, `tddy-session-files`, `tddy-session-split`, `tddy-spawn`, `tddy-ssh-key`, `tddy-stdio`, `tddy-subagent-worktree`, `tddy-task`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-usage`, `tddy-work-queue`, `tddy-workflow`, `tddy-workflow-recipes`, `tddy-worktree-service` | — |
| [`tddy-session-driver`](../../../packages/tddy-session-driver/) | lib · bin `tddy-session-driver` | 8 | 5 | — | `tddy-actions`, `tddy-agent-launch`, `tddy-cli-sessions`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-credentials`, `tddy-fs`, `tddy-host-roster`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-ssh-key`, `tddy-task`, `tddy-tool-engine` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/session-crates` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/session-crates.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-cli-sessions` → `tddy-coder` → `tddy-demo-vm-service` → `tddy-host-roster` → `tddy-demo` → `tddy-session-split` → `tddy-agent-launch` → `tddy-session-driver`.
3. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
4. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
5. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
6. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
7. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
8. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-cli-sessions\|excluded crate tddy-coder\|excluded crate tddy-demo-vm-service …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
9. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt`, then `scripts/bazel-acceptance.sh --all`.
10. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
11. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
12. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt` exits 1: every label of the 8 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (5 written or extended), so the missing targets are the only failure.

`bazel/acceptance/agent-launch.txt`:

```
# build(bazel): build coder, agent-launch, session-driver and their peers with Bazel (#bazel-rust-2 18/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/agent-launch.txt
build //packages/tddy-cli-sessions:tddy-cli-sessions
test  //packages/tddy-cli-sessions:tddy-cli-sessions-unit
test  //packages/tddy-cli-sessions:test-exposed_terminals
test  //packages/tddy-cli-sessions:test-fs_port
test  //packages/tddy-cli-sessions:test-pty_terminal_service_snapshot
test  //packages/tddy-cli-sessions:test-supervised_pane_env
test  //packages/tddy-cli-sessions:test-tmux_brokered_output
test  //packages/tddy-cli-sessions:test-tmux_exit_hook
excluded packages/tddy-cli-sessions/tests/agent_end.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/agent_env_allow_list.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/capture_recorder.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/exit_hook.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/tmux_agent_end.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/tmux_clipboard.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/tmux_mouse.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/tmux_pane_start_and_kill.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
excluded packages/tddy-cli-sessions/tests/tmux_reattach.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md
build //packages/tddy-coder:tddy-coder
test  //packages/tddy-coder:tddy-coder-unit
test  //packages/tddy-coder:test-cli_recipe
test  //packages/tddy-coder:test-daemon_toolcall_poll_regression
test  //packages/tddy-coder:test-default_free_prompt_start_slash_acceptance
test  //packages/tddy-coder:test-fs_port
test  //packages/tddy-coder:test-participant_host_port
test  //packages/tddy-coder:test-pending_question_from_mode
test  //packages/tddy-coder:test-remote_run_acceptance
test  //packages/tddy-coder:test-session_catalog_populate
test  //packages/tddy-coder:test-session_tool_path_recording
test  //packages/tddy-coder:test-two_server_parity_acceptance
test  //packages/tddy-coder:test-web_server_caller_locality
test  //packages/tddy-coder:test-web_server_frame_headers
excluded packages/tddy-coder/tests/acp_backends_from_spec_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/agent_registry_cli_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/claude_headless_from_spec_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/headless_cursor_codex_from_spec_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/presenter_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/prompt_slash_skills_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/prompt_slash_skills_lower.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/remote_bootstrap_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/spec_backend_build.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
excluded packages/tddy-coder/tests/spec_headless_backend.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md
build //packages/tddy-demo-vm-service:tddy-demo-vm-service
test  //packages/tddy-demo-vm-service:tddy-demo-vm-service-unit
build //packages/tddy-host-roster:tddy-host-roster
test  //packages/tddy-host-roster:tddy-host-roster-unit
test  //packages/tddy-host-roster:test-host_activity_diff_acceptance
test  //packages/tddy-host-roster:test-host_activity_publisher_acceptance
test  //packages/tddy-host-roster:test-host_launch_install_acceptance
test  //packages/tddy-host-roster:test-host_launch_install_roster_acceptance
test  //packages/tddy-host-roster:test-host_launch_scripts_acceptance
test  //packages/tddy-host-roster:test-host_launch_worktree_scripts_acceptance
test  //packages/tddy-host-roster:test-roster_entries_acceptance
test  //packages/tddy-host-roster:test-roster_live_view_acceptance
test  //packages/tddy-host-roster:test-session_dir_roster_source_acceptance
test  //packages/tddy-host-roster:test-session_owners
excluded packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-host-roster.md
build //packages/tddy-demo:tddy-demo
test  //packages/tddy-demo:test-acceptance_demo
build //packages/tddy-session-split:tddy-session-split
test  //packages/tddy-session-split:tddy-session-split-unit
test  //packages/tddy-session-split:test-fs_port
test  //packages/tddy-session-split:test-split_agent_wiring_acceptance
test  //packages/tddy-session-split:test-split_room_hosting_port
test  //packages/tddy-session-split:test-supervised_worktree_ops
build //packages/tddy-agent-launch:tddy-agent-launch
test  //packages/tddy-agent-launch:tddy-agent-launch-unit
test  //packages/tddy-agent-launch:test-child_back_channel_acceptance
test  //packages/tddy-agent-launch:test-clone_ssh_env
test  //packages/tddy-agent-launch:test-coder_agent_launch_acceptance
test  //packages/tddy-agent-launch:test-coder_agent_launch_on_path_acceptance
test  //packages/tddy-agent-launch:test-follow_pacing_acceptance
test  //packages/tddy-agent-launch:test-fs_port
test  //packages/tddy-agent-launch:test-host_launch_one_call_acceptance
test  //packages/tddy-agent-launch:test-host_launch_tools_guidance_acceptance
test  //packages/tddy-agent-launch:test-no_callerless_launch_helpers
test  //packages/tddy-agent-launch:test-opencode_cli_facilitation
test  //packages/tddy-agent-launch:test-peer_vault_unlock_end_to_end_acceptance
test  //packages/tddy-agent-launch:test-project_home_prompt_activity_guidance
test  //packages/tddy-agent-launch:test-remote_hook_follower_acceptance
test  //packages/tddy-agent-launch:test-remote_hooks_acceptance
test  //packages/tddy-agent-launch:test-resume_vault_unlock_acceptance
test  //packages/tddy-agent-launch:test-session_github_token_vault_unlock_acceptance
test  //packages/tddy-agent-launch:test-session_list_feed_acceptance
test  //packages/tddy-agent-launch:test-session_list_starts
test  //packages/tddy-agent-launch:test-session_start_deadline
test  //packages/tddy-agent-launch:test-slot_files_over_shell_acceptance
test  //packages/tddy-agent-launch:test-spec_launch_acceptance
test  //packages/tddy-agent-launch:test-spec_launch_conversation_rotation
test  //packages/tddy-agent-launch:test-start_effort_checks
test  //packages/tddy-agent-launch:test-start_keepalive
test  //packages/tddy-agent-launch:test-start_key_unlock_acceptance
test  //packages/tddy-agent-launch:test-start_task_log_lines
test  //packages/tddy-agent-launch:test-start_vault_unlock_acceptance
test  //packages/tddy-agent-launch:test-target_agent_tab_acceptance
test  //packages/tddy-agent-launch:test-target_shell_tab_acceptance
test  //packages/tddy-agent-launch:test-work_item_start_files_acceptance
excluded packages/tddy-agent-launch/tests/agent_env_allow_list.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/agent_token_file_renewal.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/daemon_tool_host_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/host_launch_agent_path_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/host_launch_delivery_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/host_launch_one_call_pty_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/host_launch_one_call_script_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/host_launch_worktree_overlay_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/local_own_session_ssh_key.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/per_user_agent_resolve.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/per_user_tab_jail_resolve.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/remote_hook_log_tail_ends.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/session_git_identity.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/session_pointer_sweep.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_agent_git_ssh_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_back_channel_shell_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_git_key_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/target_trust_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/termination_capture.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/transcript_follower_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
excluded packages/tddy-agent-launch/tests/user_session_spawn_guard.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md
build //packages/tddy-session-driver:tddy-session-driver
build //packages/tddy-session-driver:bin-tddy-session-driver
test  //packages/tddy-session-driver:tddy-session-driver-unit
test  //packages/tddy-session-driver:test-fs_port
excluded packages/tddy-session-driver/tests/coder_live_production.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md
excluded packages/tddy-session-driver/tests/session_driver_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md
excluded packages/tddy-session-driver/tests/session_driver_hooks_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md
excluded packages/tddy-session-driver/tests/session_driver_one_call_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-cli-sessions/tests/agent_end.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/agent_env_allow_list.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/capture_recorder.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/exit_hook.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/tmux_agent_end.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/tmux_clipboard.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/tmux_mouse.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/tmux_pane_start_and_kill.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-cli-sessions/tests/tmux_reattach.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-cli-sessions.md` |
| `packages/tddy-coder/tests/acp_backends_from_spec_acceptance.rs` | runs a workspace binary; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/agent_registry_cli_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/claude_headless_from_spec_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/headless_cursor_codex_from_spec_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/presenter_integration.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/prompt_slash_skills_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/prompt_slash_skills_lower.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/remote_bootstrap_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/spec_backend_build.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-coder/tests/spec_headless_backend.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coder.md` |
| `packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-roster.md` |
| `packages/tddy-agent-launch/tests/agent_env_allow_list.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/agent_token_file_renewal.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/clone_askpass_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/daemon_tool_host_unit.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/host_launch_agent_path_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/host_launch_delivery_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/host_launch_one_call_pty_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/host_launch_one_call_script_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/host_launch_worktree_overlay_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/local_own_session_ssh_key.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/per_user_agent_resolve.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/per_user_tab_jail_resolve.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/remote_agent_launch_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/remote_hook_log_tail_ends.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/session_git_identity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/session_pointer_sweep.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_agent_git_ssh_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_back_channel_shell_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_connection_key_acceptance.rs` | spawns a child process; runs a workspace binary; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_git_key_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_key_passphrase_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/target_trust_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/termination_capture.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/transcript_follower_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-agent-launch/tests/user_session_spawn_guard.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |
| `packages/tddy-session-driver/tests/coder_live_production.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md` |
| `packages/tddy-session-driver/tests/session_driver_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md` |
| `packages/tddy-session-driver/tests/session_driver_hooks_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md` |
| `packages/tddy-session-driver/tests/session_driver_one_call_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-driver.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.

## Technical debt & production readiness

_Populated during development._

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-agent-launch-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
