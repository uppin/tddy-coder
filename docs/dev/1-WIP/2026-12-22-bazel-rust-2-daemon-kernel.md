# Changeset: Bazel for the Rust crates, streak 2 — build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — eleven crates in three layers, one more codegen build script (terminal-rpc: two passes, OUT_DIR subdirectories)
**Snapshot mode:** full
**PR**: [#1311](https://github.com/uppin/tddy-coder/pull/1311) · **Branch**: `feature/bazel-rust-2/daemon-kernel` · **Title**: `build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel (#bazel-rust-2 9/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-daemon-kernel-initial-discovery.md`](./2026-12-22-bazel-rust-2-daemon-kernel-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (11 rows incl. root `tddy-terminal-rpc`); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-acp`](../../../packages/tddy-acp/)
- [`tddy-coding-subagent`](../../../packages/tddy-coding-subagent/)
- [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/)
- [`tddy-daemon-auth`](../../../packages/tddy-daemon-auth/)
- [`tddy-spawn`](../../../packages/tddy-spawn/)
- [`tddy-telegram`](../../../packages/tddy-telegram/)
- [`tddy-terminal-rpc`](../../../packages/tddy-terminal-rpc/)
- [`tddy-worktree-service`](../../../packages/tddy-worktree-service/)
- [`tddy-app-debug`](../../../packages/tddy-app-debug/)
- [`tddy-host-service`](../../../packages/tddy-host-service/)
- [`tddy-tool-engine`](../../../packages/tddy-tool-engine/)
- Bazel layer: `bazel/acceptance/daemon-kernel.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-daemon-kernel.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-daemon-kernel.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Layers 5–7 over the service clients: `acp`, `coding-subagent`, `daemon-kernel`, then `daemon-auth`, `spawn`, `telegram`, `terminal-rpc` (prost + generator + a tonic pass into `OUT_DIR/tonic_terminal_session/` + a descriptor pass), `worktree-service`, then `app-debug`, `host-service`, `tool-engine`.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-acp/BUILD.bazel`
- `packages/tddy-coding-subagent/BUILD.bazel`
- `packages/tddy-daemon-kernel/BUILD.bazel`
- `packages/tddy-daemon-auth/BUILD.bazel`
- `packages/tddy-spawn/BUILD.bazel`
- `packages/tddy-telegram/BUILD.bazel`
- `packages/tddy-terminal-rpc/BUILD.bazel`
- `packages/tddy-worktree-service/BUILD.bazel`
- `packages/tddy-app-debug/BUILD.bazel`
- `packages/tddy-host-service/BUILD.bazel`
- `packages/tddy-tool-engine/BUILD.bazel`
- `bazel/acceptance/daemon-kernel.txt` — this node's acceptance list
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

**Streak:** `#bazel-rust-2` — n9 of 19
**Unit:** stack `sibling-sources` — position 4 of 10 (n1 · n2 · n7 · **n9** · n10 · n12 · n14 · n17 · n18 · n19)
**Base:** `feature/bazel-rust-2/service-clients` (n7)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n7 — its crates depend on these targets (a behaviour need: they must build first); n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n7 (#1310)` service-clients (`feature/bazel-rust-2/service-clients`) | Bazel targets for `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`, `tddy-projects`, `tddy-remote-git-repo`, `tddy-session-sync`, `tddy-tui-testkit`, `tddy-github-inbox`, `tddy-session-tool-client`, `tddy-discovery`, `tddy-work-queue` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/daemon-kernel.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 3 of 7
**Greenable independently:** once n7 (#1310) is green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n10, n11
**Blocks:** n12, n14, n19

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

- [ ] Bazel targets for `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/daemon-kernel.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n7: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/daemon-kernel.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-acp`](../../../packages/tddy-acp/) | lib | 8 | 1 | — | `tddy-core`, `tddy-discovery` | — |
| [`tddy-coding-subagent`](../../../packages/tddy-coding-subagent/) | lib | 4 | 21 | — | `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-discovery`, `tddy-fs`, `tddy-usage` | — |
| [`tddy-daemon-kernel`](../../../packages/tddy-daemon-kernel/) | lib | 181 | 20 | — | `tddy-accounts`, `tddy-core`, `tddy-daemon-extensions`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-metrics`, `tddy-rpc`, `tddy-sandbox`, `tddy-service`, `tddy-ssh-key`, `tddy-stdio`, `tddy-task`, `tddy-users-file` | — |
| [`tddy-daemon-auth`](../../../packages/tddy-daemon-auth/) | lib | 72 (`unit_tests = False`: tddy-daemon-livekit, tddy-livekit) | 21 | — | `tddy-core`, `tddy-credentials`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-spawn`](../../../packages/tddy-spawn/) | lib | 58 (`unit_tests = False`: tddy-coder) | 22 | — | `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-remote-shell`, `tddy-supervisor`, `tddy-task`, `tddy-usage` | — |
| [`tddy-telegram`](../../../packages/tddy-telegram/) | lib | 19 | 2 | — | `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-terminal-rpc`](../../../packages/tddy-terminal-rpc/) | lib | 13 | 19 | — | `tddy-daemon-kernel`, `tddy-pty`, `tddy-room-client`, `tddy-rpc`, `tddy-service`, `tddy-task` · build: `tddy-codegen` | yes |
| [`tddy-worktree-service`](../../../packages/tddy-worktree-service/) | lib | 42 (`unit_tests = False`: tddy-livekit) | 26 | — | `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-github`, `tddy-github-inbox`, `tddy-projects`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-ssh-key`, `tddy-task` | — |
| [`tddy-app-debug`](../../../packages/tddy-app-debug/) | lib | 21 | 6 | — | `tddy-core`, `tddy-daemon-auth`, `tddy-daemon-kernel`, `tddy-github`, `tddy-projects`, `tddy-rpc`, `tddy-service` | — |
| [`tddy-host-service`](../../../packages/tddy-host-service/) | lib | 234 | 23 | — | `tddy-accounts`, `tddy-askpass`, `tddy-core`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-spawn`, `tddy-ssh-key`, `tddy-task`, `tddy-worktree-service` | — |
| [`tddy-tool-engine`](../../../packages/tddy-tool-engine/) | lib | 100 | 56 | — | `tddy-automations`, `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-kernel`, `tddy-discovery`, `tddy-fs`, `tddy-remote-shell`, `tddy-rpc`, `tddy-service`, `tddy-task`, `tddy-workflow`, `tddy-worktree-service` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/service-clients` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/service-clients.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-acp` → `tddy-coding-subagent` → `tddy-daemon-kernel` → `tddy-daemon-auth` → `tddy-spawn` → `tddy-telegram` → `tddy-terminal-rpc` → `tddy-worktree-service` → `tddy-app-debug` → `tddy-host-service` → `tddy-tool-engine`.
3. [ ] `tddy-terminal-rpc`: `build_script = True, protoc = True, build_deps = ["//packages/tddy-codegen"]` (n2's options); check its `OUT_DIR` subdirectories and the descriptor set reach the library.
4. [ ] Update `2026-12-22-bazel-protobuf-codegen-build-scripts.md`: `tddy-terminal-rpc` done; only `tddy-index-daemon` (n19) remains.
5. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
6. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
7. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
8. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
9. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
10. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-acp\|excluded crate tddy-coding-subagent\|excluded crate tddy-daemon-kernel …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
11. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/daemon-kernel.txt`, then `scripts/bazel-acceptance.sh --all`.
12. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
13. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
14. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/daemon-kernel.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/daemon-kernel.txt` exits 1: every label of the 11 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (7 written or extended), so the missing targets are the only failure.

`bazel/acceptance/daemon-kernel.txt`:

```
# build(bazel): build daemon-kernel, terminal-rpc, tool-engine and the other daemon crates with Bazel (#bazel-rust-2 9/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/daemon-kernel.txt
build //packages/tddy-acp:tddy-acp
test  //packages/tddy-acp:tddy-acp-unit
test  //packages/tddy-acp:test-provider_agent_acceptance
build //packages/tddy-coding-subagent:tddy-coding-subagent
test  //packages/tddy-coding-subagent:tddy-coding-subagent-unit
test  //packages/tddy-coding-subagent:test-cancel_request_targets_one_parked_request
test  //packages/tddy-coding-subagent:test-catalog_acceptance
test  //packages/tddy-coding-subagent:test-fs_port
test  //packages/tddy-coding-subagent:test-headless_sweep_isolation
test  //packages/tddy-coding-subagent:test-headless_written_files
test  //packages/tddy-coding-subagent:test-no_agent_names
test  //packages/tddy-coding-subagent:test-parked_request_reports_its_tool_kind
test  //packages/tddy-coding-subagent:test-permission_wording_acceptance
test  //packages/tddy-coding-subagent:test-registry_driven_agents
test  //packages/tddy-coding-subagent:test-spec_confinement_unit
test  //packages/tddy-coding-subagent:test-sweep_headless_dirs
test  //packages/tddy-coding-subagent:test-transports_acceptance
excluded packages/tddy-coding-subagent/tests/coding_agent_session_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/conversation_updates_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/headless_session_permission_yield.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/headless_session_turns.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/main_agent_answer_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/permission_defer_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/permission_frames_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/permission_yield_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
excluded packages/tddy-coding-subagent/tests/session_hooks_lifetime.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md
build //packages/tddy-daemon-kernel:tddy-daemon-kernel
test  //packages/tddy-daemon-kernel:tddy-daemon-kernel-unit
test  //packages/tddy-daemon-kernel:test-agent_notification_limits_unit
test  //packages/tddy-daemon-kernel:test-common_room_forwarding
test  //packages/tddy-daemon-kernel:test-first_login_enrolment_acceptance
test  //packages/tddy-daemon-kernel:test-fs_port
test  //packages/tddy-daemon-kernel:test-git_network_timeout_config_unit
test  //packages/tddy-daemon-kernel:test-ios_simulator_binary_resolution
test  //packages/tddy-daemon-kernel:test-metrics_config_unit
test  //packages/tddy-daemon-kernel:test-metrics_store_config_unit
test  //packages/tddy-daemon-kernel:test-notification_markdown_unit
test  //packages/tddy-daemon-kernel:test-operator_channel_acceptance
test  //packages/tddy-daemon-kernel:test-peer_calls
test  //packages/tddy-daemon-kernel:test-relay_mode_acceptance
test  //packages/tddy-daemon-kernel:test-removed_agent_keys_unit
test  //packages/tddy-daemon-kernel:test-retired_project_home_key
test  //packages/tddy-daemon-kernel:test-spawn_as_user_github_tokens
test  //packages/tddy-daemon-kernel:test-x11vnc_binary_resolution
excluded packages/tddy-daemon-kernel/tests/kernel_surface_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md
excluded packages/tddy-daemon-kernel/tests/pre_exec_stages_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md
excluded packages/tddy-daemon-kernel/tests/privilege_change_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md
excluded packages/tddy-daemon-kernel/tests/telegram_extraction_shape.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md
build //packages/tddy-daemon-auth:tddy-daemon-auth
test  //packages/tddy-daemon-auth:test-auth_service_acceptance
test  //packages/tddy-daemon-auth:test-auth_without_livekit_acceptance
test  //packages/tddy-daemon-auth:test-credential_vault_guard_acceptance
test  //packages/tddy-daemon-auth:test-dependency_boundary_unit
test  //packages/tddy-daemon-auth:test-dev_vault_without_passphrase_acceptance
test  //packages/tddy-daemon-auth:test-device_login_acceptance
test  //packages/tddy-daemon-auth:test-fs_port
test  //packages/tddy-daemon-auth:test-login_opens_the_credential_store_acceptance
test  //packages/tddy-daemon-auth:test-open_vault_idle_expiry_acceptance
test  //packages/tddy-daemon-auth:test-pending_login_expiry_acceptance
test  //packages/tddy-daemon-auth:test-per_daemon_signing_identity_acceptance
test  //packages/tddy-daemon-auth:test-pr_lookup_credentials_acceptance
test  //packages/tddy-daemon-auth:test-token_minting_port
test  //packages/tddy-daemon-auth:test-vault_backoff_shared_acceptance
test  //packages/tddy-daemon-auth:test-vault_lifetime_config_acceptance
test  //packages/tddy-daemon-auth:test-vault_passphrase_from_this_machine_acceptance
test  //packages/tddy-daemon-auth:test-vault_unlock_across_restart_acceptance
excluded packages/tddy-daemon-auth/tests/auth_storage_posture_warning_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md
excluded packages/tddy-daemon-auth/tests/cross_crate_session_token_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md
excluded packages/tddy-daemon-auth/tests/login_time_token_store_is_retired.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md
excluded packages/tddy-daemon-auth/tests/token_service_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md
build //packages/tddy-spawn:tddy-spawn
test  //packages/tddy-spawn:test-clone_env
test  //packages/tddy-spawn:test-clone_env_openssh_version
test  //packages/tddy-spawn:test-clone_request_env
test  //packages/tddy-spawn:test-cross_user_child_logs
test  //packages/tddy-spawn:test-fs_port
test  //packages/tddy-spawn:test-git_progress
test  //packages/tddy-spawn:test-grpc_spawn_contract
test  //packages/tddy-spawn:test-supervisor_routing
excluded packages/tddy-spawn/tests/agent_def_spawn_argv_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/brokered_user_runner.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/child_exit_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/clone_privilege_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/clone_progress_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/os_user_shell.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/os_user_shell_through_a_supervisor.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/pre_exec_safety.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/provider_route_file.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/session_git_environment.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/spawn_session_id_uuid_v7.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/supervised_clone_plan.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/usage_context_spawn.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
excluded packages/tddy-spawn/tests/worker_concurrency_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md
build //packages/tddy-telegram:tddy-telegram
test  //packages/tddy-telegram:tddy-telegram-unit
test  //packages/tddy-telegram:test-fs_port
test  //packages/tddy-telegram:test-telegram_integration_status_acceptance
build //packages/tddy-terminal-rpc:tddy-terminal-rpc
test  //packages/tddy-terminal-rpc:tddy-terminal-rpc-unit
test  //packages/tddy-terminal-rpc:test-bridge
test  //packages/tddy-terminal-rpc:test-fs_port
test  //packages/tddy-terminal-rpc:test-local_pty_relay
test  //packages/tddy-terminal-rpc:test-pty_relay_room_join
test  //packages/tddy-terminal-rpc:test-pty_relay_room_opening
test  //packages/tddy-terminal-rpc:test-recorded_history_acceptance
test  //packages/tddy-terminal-rpc:test-stream_resync_acceptance
test  //packages/tddy-terminal-rpc:test-stream_snapshot_acceptance
test  //packages/tddy-terminal-rpc:test-terminal_history_parity_acceptance
test  //packages/tddy-terminal-rpc:test-terminal_kind_sandbox_agent_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_sandbox_wrapper_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_target_agent_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_target_tmux_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_target_wrapper_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_tmux_new_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_unit
test  //packages/tddy-terminal-rpc:test-terminal_kind_wrappers_unit
test  //packages/tddy-terminal-rpc:test-terminal_session_bidi_acceptance
test  //packages/tddy-terminal-rpc:test-terminal_session_service_acceptance
build //packages/tddy-worktree-service:tddy-worktree-service
test  //packages/tddy-worktree-service:test-base_sync_cache_unit
test  //packages/tddy-worktree-service:test-filesystem_space_unit
test  //packages/tddy-worktree-service:test-fs_port
test  //packages/tddy-worktree-service:test-pull_request_view_acceptance
test  //packages/tddy-worktree-service:test-worktree_size_calculator_acceptance
excluded packages/tddy-worktree-service/tests/base_freshness_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/branch_owner_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/cut_base_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_git_relay_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_git_service_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_git_ssh_clone_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/remote_pack_over_shell_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/stream_read_worktree_file_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/stream_read_worktree_file_rpc_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/stream_worktree_stats_rpc.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktree_files_rpc.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktree_loss.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktree_session_actions_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktree_sync_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktrees_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
excluded packages/tddy-worktree-service/tests/worktrees_rpc.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md
build //packages/tddy-app-debug:tddy-app-debug
test  //packages/tddy-app-debug:tddy-app-debug-unit
test  //packages/tddy-app-debug:test-audit
test  //packages/tddy-app-debug:test-eval_calls
test  //packages/tddy-app-debug:test-eval_routing
test  //packages/tddy-app-debug:test-gate_conditions
test  //packages/tddy-app-debug:test-request_pump
test  //packages/tddy-app-debug:test-window_routing
build //packages/tddy-host-service:tddy-host-service
test  //packages/tddy-host-service:tddy-host-service-unit
test  //packages/tddy-host-service:test-askpass_prompt_rpc
test  //packages/tddy-host-service:test-coder_derived_hosts_acceptance
test  //packages/tddy-host-service:test-coder_schedule_rest_acceptance
test  //packages/tddy-host-service:test-coder_workspaces_acceptance
test  //packages/tddy-host-service:test-derived_host_resolution_acceptance
test  //packages/tddy-host-service:test-derived_hosts_acceptance
test  //packages/tddy-host-service:test-derived_hosts_identity_acceptance
test  //packages/tddy-host-service:test-fs_port
test  //packages/tddy-host-service:test-github_cli_environment
test  //packages/tddy-host-service:test-host_prompts_principal_rpc
test  //packages/tddy-host-service:test-host_roster_rpc_acceptance
test  //packages/tddy-host-service:test-host_shutdown_rpc_acceptance
test  //packages/tddy-host-service:test-ios_simulator_channels
test  //packages/tddy-host-service:test-ios_simulator_listing
test  //packages/tddy-host-service:test-operator_prompt_store_peers_rpc
test  //packages/tddy-host-service:test-operator_prompt_store_rpc
test  //packages/tddy-host-service:test-peer_routing
test  //packages/tddy-host-service:test-stream_host_prompts_rpc
test  //packages/tddy-host-service:test-supervised_probes
excluded packages/tddy-host-service/tests/brokered_agent_probe.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md
excluded packages/tddy-host-service/tests/coder_lifecycle_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md
excluded packages/tddy-host-service/tests/coder_schedule_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md
excluded packages/tddy-host-service/tests/host_lifecycle_rpc_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md
build //packages/tddy-tool-engine:tddy-tool-engine
test  //packages/tddy-tool-engine:tddy-tool-engine-unit
test  //packages/tddy-tool-engine:test-automation_event_tools
test  //packages/tddy-tool-engine:test-automation_tools
test  //packages/tddy-tool-engine:test-conversation_spawner_scope
test  //packages/tddy-tool-engine:test-disk_refresh_schema
test  //packages/tddy-tool-engine:test-exec_shell_no_tddy_env
test  //packages/tddy-tool-engine:test-fs_port
test  //packages/tddy-tool-engine:test-grep_context_acceptance
test  //packages/tddy-tool-engine:test-lsp_dispatch_test
test  //packages/tddy-tool-engine:test-metrics_tools
test  //packages/tddy-tool-engine:test-project_home_answer_question_tool
test  //packages/tddy-tool-engine:test-project_home_inbox_tools
test  //packages/tddy-tool-engine:test-project_home_lifecycle_tools
test  //packages/tddy-tool-engine:test-project_home_notify_tool
test  //packages/tddy-tool-engine:test-project_home_target_host
test  //packages/tddy-tool-engine:test-project_home_terminal_tools
test  //packages/tddy-tool-engine:test-project_home_turn_tools
test  //packages/tddy-tool-engine:test-project_home_watch_stream_tools
test  //packages/tddy-tool-engine:test-project_home_watch_tools
test  //packages/tddy-tool-engine:test-read_lints_stub_test
test  //packages/tddy-tool-engine:test-read_window_engine_red
test  //packages/tddy-tool-engine:test-relayed_shell_github_tokens
test  //packages/tddy-tool-engine:test-remote_shell_exec_acceptance
test  //packages/tddy-tool-engine:test-search_window_engine
test  //packages/tddy-tool-engine:test-session_display_name_reports
test  //packages/tddy-tool-engine:test-session_follow_paging
test  //packages/tddy-tool-engine:test-session_message_tools
test  //packages/tddy-tool-engine:test-start_ledger
test  //packages/tddy-tool-engine:test-start_ledger_base
test  //packages/tddy-tool-engine:test-start_ledger_target_branch
test  //packages/tddy-tool-engine:test-start_options
test  //packages/tddy-tool-engine:test-start_session_effort
test  //packages/tddy-tool-engine:test-start_session_schema
test  //packages/tddy-tool-engine:test-str_replace_edited_region
test  //packages/tddy-tool-engine:test-str_replace_occurrence_count
test  //packages/tddy-tool-engine:test-terminal_keys
test  //packages/tddy-tool-engine:test-terminal_typing
test  //packages/tddy-tool-engine:test-terminate_session_schema
test  //packages/tddy-tool-engine:test-work_group_session_access
test  //packages/tddy-tool-engine:test-work_group_tools
test  //packages/tddy-tool-engine:test-work_item_annotation_tools
test  //packages/tddy-tool-engine:test-work_item_commit_flow_tools
test  //packages/tddy-tool-engine:test-work_item_file_tools_session_sources
test  //packages/tddy-tool-engine:test-work_item_link_tools
test  //packages/tddy-tool-engine:test-work_queue_access
test  //packages/tddy-tool-engine:test-work_queue_land_tools
test  //packages/tddy-tool-engine:test-work_queue_lineage_tools
test  //packages/tddy-tool-engine:test-work_queue_schedule_tools
test  //packages/tddy-tool-engine:test-work_queue_tools_catalogue
test  //packages/tddy-tool-engine:test-work_queue_waves_tools
test  //packages/tddy-tool-engine:test-worktree_entry_free_space
excluded packages/tddy-tool-engine/tests/execute_tool_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
excluded packages/tddy-tool-engine/tests/shell_containment_red.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
excluded packages/tddy-tool-engine/tests/start_session_args_parity.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
excluded packages/tddy-tool-engine/tests/tool_engine_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
excluded packages/tddy-tool-engine/tests/work_queue_vocabulary.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
excluded packages/tddy-tool-engine/tests/worktree_tools_parity.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-coding-subagent/tests/coding_agent_session_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/conversation_updates_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/headless_session_permission_yield.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/headless_session_turns.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/main_agent_answer_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_defer_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_frames_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/permission_yield_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-coding-subagent/tests/session_hooks_lifetime.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-coding-subagent.md` |
| `packages/tddy-daemon-kernel/tests/kernel_surface_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/pre_exec_stages_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/privilege_change_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-kernel/tests/telegram_extraction_shape.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-kernel.md` |
| `packages/tddy-daemon-auth/tests/auth_storage_posture_warning_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/cross_crate_session_token_acceptance.rs` | uses excluded crate tddy-daemon-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/login_time_token_store_is_retired.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/tests/token_service_acceptance.rs` | uses excluded crate tddy-daemon-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-daemon-auth/src (unit tests)` | uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `packages/tddy-spawn/tests/agent_def_spawn_argv_unit.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/brokered_user_runner.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/child_exit_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/clone_privilege_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/clone_progress_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/os_user_shell.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/os_user_shell_through_a_supervisor.rs` | needs a sandbox; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/pre_exec_safety.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/provider_route_file.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/session_git_environment.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/spawn_session_id_uuid_v7.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/supervised_clone_plan.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/usage_context_spawn.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/tests/worker_concurrency_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-spawn/src (unit tests)` | uses excluded crate tddy-coder | `docs/dev/todo/2026-12-22-bazel-tests-tddy-spawn.md` |
| `packages/tddy-worktree-service/tests/base_freshness_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/branch_owner_unit.rs` | uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/cut_base_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` | spawns a child process; runs git; needs docker; uses excluded crate tddy-daemon-livekit; uses excluded crate tddy-livekit; uses excluded crate tddy-livekit-testkit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_relay_acceptance.rs` | spawns a child process; runs git; uses excluded crate tddy-livekit; uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_service_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_ssh_clone_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_git_ssh_serve_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/remote_pack_over_shell_acceptance.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_acceptance.rs` | spawns a child process; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_read_worktree_file_rpc_acceptance.rs` | spawns a child process; runs git; reads sibling packages; uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/stream_worktree_stats_rpc.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/target_worktree_actions_acceptance.rs` | spawns a child process; runs git; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/target_worktree_stats_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_files_rpc.rs` | spawns a child process; runs git; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_key_gate_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_loss.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_session_actions_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktree_sync_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktrees_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/tests/worktrees_rpc.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-worktree-service/src (unit tests)` | uses excluded crate tddy-livekit | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `packages/tddy-host-service/tests/brokered_agent_probe.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/coder_lifecycle_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/coder_schedule_acceptance.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-host-service/tests/host_lifecycle_rpc_acceptance.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-host-service.md` |
| `packages/tddy-tool-engine/tests/execute_tool_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/shell_containment_red.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/start_session_args_parity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/tool_engine_acceptance.rs` | uses excluded crate tddy-session-lifecycle | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/work_queue_vocabulary.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `packages/tddy-tool-engine/tests/worktree_tools_parity.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-daemon-kernel-initial-discovery.md`)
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
