# Changeset: Bazel for the Rust crates, streak 3 — build tddy-daemon with Bazel

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — top-level daemon lib + bin (45 ws deps, 11 ws dev-deps, 48 integration tests + unit), re-enables tddy-model-registry
**Snapshot mode:** full
**PR**: [#1347](https://github.com/uppin/tddy-coder/pull/1347) · **Branch**: `feature/bazel-rust-3/daemon` · **Title**: `build(bazel): build tddy-daemon with Bazel (#bazel-rust-3 9/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-daemon-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-model-registry.md`](../todo/2026-12-22-bazel-tests-tddy-model-registry.md) — **✅ RESOLVED HERE**: Adding `//packages/tddy-daemon` and `//packages/tddy-session-lifecycle` to `tddy-model-registry`'s `dev_deps`, dropping `unit_tests = False` and `excluded_tests` closes the entire TODO; `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Drops `tddy-daemon` row (leaving only `tddy-desktop` for `n10` to close).
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Completes step 3; `n10` claims final deletion.
- **Code issues:** `packages/tddy-daemon/docs/code-issues/` has 4 open unclaimed code-shape findings + 1 already marked Resolved in #1145 — all unrelated to adding Bazel files.

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 5, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-daemon` (`packages/tddy-daemon`) | `wiring` | Moves onto Bazel (multi-user composition root and binary) |
| `tddy-model-registry` (`packages/tddy-model-registry`) | `deep_module` | **Cuts forbidden test edge `tddy-model-registry` → `tddy-daemon`** and re-enables `tddy-model-registry-unit` + `test-model_registry_service_acceptance` |

- **Forbidden edge cut (3 of 3 wave-3 "edges no row may hold"):**
  - **`tddy-model-registry` → `tddy-daemon` (test-only):** `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` (lines 620 & 634) is the ONLY Rust code in `tddy-model-registry` importing `tddy_daemon` — and it only uses `tddy_daemon::config::DaemonConfig`, which is merely a re-export of `tddy_daemon_kernel::config::DaemonConfig` (`tddy-daemon-kernel` is already a direct dependency of `tddy-model-registry`!).
  - **Fix:** Swap those 2 lines in `model_registry_service_acceptance.rs` to `tddy_daemon_kernel::config::DaemonConfig`, delete `tddy-daemon = { path = "../tddy-daemon" }` from `packages/tddy-model-registry/Cargo.toml` `[dev-dependencies]`, remove `unit_tests = False` and `excluded_tests` in `packages/tddy-model-registry/BUILD.bazel` (without adding `//packages/tddy-daemon` to `dev_deps`). **Wave-3 forbidden edges reach 0!**
- **Edges added (rule 11):**
  - `//packages/tddy-daemon:*` (`wiring`) → its existing workspace dependencies (a wiring node may depend on any class).
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-daemon` from `_OFF_BAZEL` to `_ON_BAZEL` (auto-included in `FLAT_DEPENDENCY_PACKAGES`).
- **Allowlist rows:** 0 `waits_for` rows, 0 rows cut, 0 rows added.
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before / after | Test lines before / after | Treatment |
  |---|---|---|---|
  | `tddy-daemon` | 6,167 / 6,167 | **17,513** (over limit) / **17,513** | **none** (Bazel migration adds 0 Rust lines; test split tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |
  | `tddy-model-registry` | 2,464 / 2,464 | 3,402 / 3,402 | none |

## Affected packages

- [`tddy-daemon`](../../../packages/tddy-daemon/)
- Bazel layer: `bazel/acceptance/daemon.txt`, root `BUILD.bazel`, `packages/tddy-model-registry/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-daemon` (lib + `bin-tddy-daemon`, 45 workspace deps, 11 dev-deps, 48 integration tests + unit tests, leaving only the 7 Docker LiveKit container tests excluded) onto Bazel, and re-enable `tddy-model-registry`'s remaining tests (`model_registry_service_acceptance.rs` + unit tests, closing its TODO). After this node every non-Tauri Rust crate in the workspace is on Bazel.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-daemon/BUILD.bazel`: `tddy_rust_crate` with `bins = {"tddy-daemon": "src/main.rs"}`, all 45 workspace deps, 11 dev-deps, `test_bins` (`tddy-daemon`, `tddy-index-daemon`, `tddy-tools`), `test_data` (`//:workspace-cargo-files`, `//:dev.daemon.yaml`, `//:dev.desktop.yaml`, etc.), unit + 41 non-Docker integration tests (7 LiveKit container tests excluded)
- Root `BUILD.bazel`: move `tddy-daemon` from `_OFF_BAZEL` to `_ON_BAZEL`
- Re-enable `tddy-model-registry` (`dev_deps += ["//packages/tddy-daemon", "//packages/tddy-session-lifecycle"]`, drop `unit_tests = False` and `excluded_tests`, remove old `excluded` line from `bazel/acceptance/sandbox-runner.txt`), plus any `tddy-session-lifecycle` test that only waited on `bin-tddy-daemon` (Lesson 38)
- `bazel/acceptance/daemon.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - **Cut forbidden test edge `tddy-model-registry` → `tddy-daemon`:** replace the 2 `tddy_daemon::config::DaemonConfig` lines in `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs` with `tddy_daemon_kernel::config::DaemonConfig` and remove `tddy-daemon` from `packages/tddy-model-registry/Cargo.toml` `[dev-dependencies]` (never adding `//packages/tddy-daemon` to `tddy-model-registry/BUILD.bazel`)
  - Re-enable `tddy-model-registry-unit` and `test-model_registry_service_acceptance` in `packages/tddy-model-registry/BUILD.bazel`
  - Root `BUILD.bazel`: move `tddy-daemon` from `_OFF_BAZEL` to `_ON_BAZEL` (`FLAT_DEPENDENCY_PACKAGES`)
  - Verify `scripts/flat-dependencies-check.sh` exits 0

## Boundaries

- Does not run the 7 Docker LiveKit container tests in `tddy-daemon` under Bazel (operator decision 2026-12-23: excluded with TODO)
- Does not move `tddy-desktop` (`n10` owns it and closes the 3 native-SDK cause TODOs)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n9 of 10
**Unit:** stack `libwebrtc-livekit` — position 9 of 10 (n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · **n9** · n10)
**Base:** `feature/bazel-rust-3/telegram-control` (`n8 (#1346)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)`, `n5 (#1343)`, `n7 (#1345)`, `n8 (#1346)`; unblocks `n10` (`tddy-desktop`)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, `//packages/tddy-livekit-testkit` | `tddy-daemon` dev-deps | modify `n1 (#1339)`'s Bazel targets |
| `n2 (#1340)` daemon-livekit (`feature/bazel-rust-3/daemon-livekit`) | `//packages/tddy-daemon-livekit`, `//packages/tddy-room-testkit` | `tddy-daemon` normal + dev deps | modify `n2 (#1340)`'s Bazel targets |
| `n3 (#1341)` livekit-clis (`feature/bazel-rust-3/livekit-clis`) | `//packages/tddy-tools-cli` + multi-package `test_bins` | `test_bins` for `tddy-tools`, `tddy-index-daemon`, `tddy-daemon` | modify `n3 (#1341)`'s Bazel targets |
| `n5 (#1343)` session-lifecycle (`feature/bazel-rust-3/session-lifecycle`) | `//packages/tddy-session-lifecycle` | `tddy-daemon` normal dep | modify `n5 (#1343)`'s Bazel targets |
| `n7 (#1345)` daemon-rpc (`feature/bazel-rust-3/daemon-rpc`) | `//packages/tddy-daemon-rpc` | `tddy-daemon` normal dep | modify `n7 (#1345)`'s Bazel targets |
| `n8 (#1346)` telegram-control (`feature/bazel-rust-3/telegram-control`) | `//packages/tddy-telegram-control` | `tddy-daemon` normal dep | modify `n8 (#1346)`'s Bazel targets |
| `#1357` flat-dependencies-policy (standalone off `master`) | `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Cuts forbidden edge `tddy-model-registry` → `tddy-daemon` (final wave-3 edge no row may hold) | add `//packages/tddy-daemon` to `tddy-model-registry/BUILD.bazel` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/daemon.txt`, the acceptance list below
- `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md` listing the 7 LiveKit server container tests so the runner's `excluded` check passes
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 5 of 6
**Greenable independently:** once `n7 (#1345)` (`daemon-rpc`) and `n8 (#1346)` (`telegram-control`) (and their ancestors `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)`, `n5 (#1343)`) are green: `tddy-daemon` depends on all of them
**Concurrent with:** none (Wave 5; unblocks Wave 6 `n10` `tauri-desktop`)
**Blocks:** `n10` (`tauri-desktop`)

The streak's real dependency edges (`⇐` behaviour need, `←` surface only):

```
n1 libwebrtc-livekit:    —
n2 daemon-livekit:       ⇐ n1
n3 livekit-clis:         ⇐ n1
n4 screenshare-bridges:  ⇐ n1
n5 session-lifecycle:    ⇐ n1, n2, n3
n6 livekit-e2e-compat:   ⇐ n1, n2, n3
n7 daemon-rpc:           ⇐ n1, n2, n3, n5
n8 telegram-control:     ⇐ n3, n5
n9 daemon:               ⇐ n1, n2, n3, n5, n7, n8
n10 tauri-desktop:       ⇐ n5, n9
```

Stack: `libwebrtc-livekit` — `n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10` — waves `1 2 2 2 3 3 4 4 5 6` (non-decreasing).
Streak order = waves concatenated, blockers leading each wave (transitive dependents in brackets):
- Wave 1: `n1 (#1339)` (9)
- Wave 2: `n2 (#1340)` (6), `n3 (#1341)` (6), `n4 (#1342)` (0)
- Wave 3: `n5 (#1343)` (4), `n6 (#1344)` (0)
- Wave 4: `n7 (#1345)` (2), `n8 (#1346)` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6 (#1344)` above `n5 (#1343)`, and `n8 (#1346)` above `n7 (#1345)` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-daemon` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/daemon.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/telegram-control`, `tddy-daemon` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-daemon` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-daemon`](../../../packages/tddy-daemon/) | `True` | `tddy-daemon` | — | `tddy-accounts`, `tddy-actions`, `tddy-agent-launch`, `tddy-app-debug`, `tddy-bsp`, `tddy-coder`, `tddy-coding-agent-specs`, `tddy-connectrpc`, `tddy-core`, `tddy-credential-sync`, `tddy-credentials`, `tddy-daemon-auth`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-daemon-rpc`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-github`, `tddy-host-roster`, `tddy-host-service`, `tddy-limits`, `tddy-lsp`, `tddy-lsp-executor`, `tddy-metrics`, `tddy-metrics-store`, `tddy-model-registry`, `tddy-projects`, `tddy-remote-shell`, `tddy-rpc`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-service`, `tddy-session-activity`, `tddy-session-lifecycle`, `tddy-spawn`, `tddy-ssh-key`, `tddy-task`, `tddy-telegram`, `tddy-telegram-control`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-vm`, `tddy-worktree-service` | `tddy-fs`, `tddy-github`, `tddy-index-daemon`, `tddy-livekit`, `tddy-livekit-testkit`, `tddy-room-testkit`, `tddy-sandbox`, `tddy-session-files`, `tddy-stdio`, `tddy-testing-commons`, `tddy-workspace-bins` | 41 incl / 7 excl |

#### Re-enabled tests in already-on-Bazel crates (Lesson 38)

| Crate | Target re-enabled | Previously excluded in | TODO |
|---|---|---|---|
| `tddy-model-registry` | `test  //packages/tddy-model-registry:tddy-model-registry-unit` | bazel/acceptance/sandbox-runner.txt (unit_tests = False removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` |
| `tddy-model-registry` | `test  //packages/tddy-model-registry:test-model_registry_service_acceptance` | bazel/acceptance/sandbox-runner.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-model-registry.md` |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/telegram-control` (`/pr-stack-rebase`) and confirm predecessor acceptance passes. Confirm `bazel/acceptance/daemon.txt` fails with missing `//packages/tddy-daemon` (and `excluded` check passes).
2. [ ] Write `packages/tddy-daemon/BUILD.bazel` (`bins = {"tddy-daemon": "src/main.rs"}`, all 45 workspace `deps`, 11 `dev_deps`, `test_bins` for `tddy-daemon`, `tddy-index-daemon`, `tddy-tools`, `test_data` for `//:workspace-cargo-files`, `//:dev.daemon.yaml`, `//:dev.desktop.yaml`, `//:dev.supervisor.yaml`, `excluded_tests` for the 7 LiveKit container tests).
3. [ ] Move `tddy-daemon` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Re-enable `tddy-model-registry` (`dev_deps += ["//packages/tddy-daemon", "//packages/tddy-session-lifecycle"]`, remove `unit_tests = False` and `excluded_tests`, remove old `excluded` line from `bazel/acceptance/sandbox-runner.txt`), and grep `docs/dev/todo/*bazel*` for `tddy-daemon` (Lesson 38: re-enable any `tddy-session-lifecycle` test that only waited on `bin-tddy-daemon`).
5. [ ] Run all non-Docker targets in `bazel/acceptance/daemon.txt` (Lesson 34: screen first, note `num-bigint-dig` RSA keygen timing in `tddy-daemon-unit` under unoptimized dev mode — check whether `tddy-daemon` needs `opt-level` or passes within timeout; fix any fixed `temp_dir().join(...)` if hit under `--runs_per_test=20`).
6. [ ] Diff `bazel query 'kind(rust_test, //packages/tddy-daemon:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-daemon` (Lesson 13).
7. [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt`, then `scripts/bazel-acceptance.sh --all`.
8. [ ] Update cause TODO rows (`2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-rust-3-native-sdks.md`), record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run scoped `./test -p tddy-daemon` if Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] **Cut forbidden edge `tddy-model-registry` → `tddy-daemon`:** replace `tddy_daemon::config::DaemonConfig` with `tddy_daemon_kernel::config::DaemonConfig` at lines 620 & 634 of `packages/tddy-model-registry/tests/model_registry_service_acceptance.rs`, and remove `tddy-daemon` from `packages/tddy-model-registry/Cargo.toml` `[dev-dependencies]`.
2. [ ] In `packages/tddy-model-registry/BUILD.bazel`, remove `unit_tests = False` and `excluded_tests = ["tests/model_registry_service_acceptance.rs"]` (relying on `//packages/tddy-session-lifecycle` already wired in `#1343` under `T22`, with NO `//packages/tddy-daemon` dep!).
3. [ ] Move `tddy-daemon` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`.
4. [ ] Verify `scripts/flat-dependencies-check.sh` and `scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt` exit 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/daemon.txt` (`2 build`, `44 test`, `7 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 1 new crate TODO file(s)); every target crate (`packages/tddy-daemon`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/daemon.txt`:

```
# build(bazel): build tddy-daemon with Bazel (#bazel-rust-3 9/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/daemon.txt
build //packages/tddy-daemon:tddy-daemon
build //packages/tddy-daemon:bin-tddy-daemon
test  //packages/tddy-daemon:tddy-daemon-unit
test  //packages/tddy-daemon:test-accounts_stub_daemon_acceptance
test  //packages/tddy-daemon:test-app_debug_settings_acceptance
test  //packages/tddy-daemon:test-code_index_watch_acceptance
test  //packages/tddy-daemon:test-code_navigation_acceptance
test  //packages/tddy-daemon:test-code_session_acceptance
test  //packages/tddy-daemon:test-coder_deployment_probe
test  //packages/tddy-daemon:test-coder_workspace_source
test  //packages/tddy-daemon:test-daemon_config_service
test  //packages/tddy-daemon:test-embedded_runtime
test  //packages/tddy-daemon:test-fs_port
test  //packages/tddy-daemon:test-host_registry_load
test  //packages/tddy-daemon:test-index_daemon_lifecycle_acceptance
test  //packages/tddy-daemon:test-livekit_service_registration_acceptance
test  //packages/tddy-daemon:test-local_socket_family_wiring_acceptance
test  //packages/tddy-daemon:test-local_socket_reachability_acceptance
test  //packages/tddy-daemon:test-local_token_uds
test  //packages/tddy-daemon:test-metrics_endpoint_acceptance
test  //packages/tddy-daemon:test-metrics_grpc_counting
test  //packages/tddy-daemon:test-multi_host_acceptance
test  //packages/tddy-daemon:test-optional_github_acceptance
test  //packages/tddy-daemon:test-orchestrator_target_start_acceptance
test  //packages/tddy-daemon:test-plan_dialog_acceptance
test  //packages/tddy-daemon:test-provider_model_probe
test  //packages/tddy-daemon:test-provider_route_listing_acceptance
test  //packages/tddy-daemon:test-relay_e2e_acceptance
test  //packages/tddy-daemon:test-relay_idle_shutdown_acceptance
test  //packages/tddy-daemon:test-relay_idle_wired_acceptance
test  //packages/tddy-daemon:test-relay_runtime_acceptance
test  //packages/tddy-daemon:test-removed_agent_config_acceptance
test  //packages/tddy-daemon:test-runtime_notification_subscriber_acceptance
test  //packages/tddy-daemon:test-server_agent_tool_socket_acceptance
test  //packages/tddy-daemon:test-server_options_acceptance
test  //packages/tddy-daemon:test-service_registration_acceptance
test  //packages/tddy-daemon:test-session_attach_cross_host_acceptance
test  //packages/tddy-daemon:test-session_isolation
test  //packages/tddy-daemon:test-staging_forwarding_acceptance
test  //packages/tddy-daemon:test-startup_session_pointer_sweep
test  //packages/tddy-daemon:test-startup_stack_migration_acceptance
test  //packages/tddy-daemon:test-test_placement
test  //packages/tddy-daemon:test-unbundle_endpoint
test  //packages/tddy-daemon:test-unbundle_tools_dependency_dropped
excluded packages/tddy-daemon/tests/common_room_key_trust_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/first_login_enrolment_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/runtime_signing_identity_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/session_agent_remote_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/session_room_cross_host_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
excluded packages/tddy-daemon/tests/split_session_resume_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md
test  //packages/tddy-model-registry:tddy-model-registry-unit
test  //packages/tddy-model-registry:test-model_registry_service_acceptance
```

### Initially screened excluded tests

- `packages/tddy-daemon/tests/common_room_key_trust_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/first_login_enrolment_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/remote_managed_worktree_cross_host_acceptance.rs` — docker-livekit-container, nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/runtime_signing_identity_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/session_agent_remote_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/session_room_cross_host_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)
- `packages/tddy-daemon/tests/split_session_resume_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon.md`)

### Links revised in pass 2

- **No link changed** for `n9 (#1347)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4 (#1342)` and `n6 (#1344)` inside Waves 2 and 3.
  2. **External `MODULE.bazel` dependencies approved (`n1 (#1339)`):** `http_archive` for the 4 pinned `webrtc-a545de4` prebuilt `libwebrtc` zips (`github.com/livekit/rust-sdks`) + BCR `platforms` and `rules_cc` (zero new Cargo crates).
  3. **Platform scope & planner host:** pin all 4 host `libwebrtc` archives; macOS is the primary acceptance host; document Linux host prerequisites (`clang++ >= 21`, `pkg-config` for `glib-2.0`/`pipewire`/`webkit2gtk-4.1`). On the 13G-free Linux planner host (`mantas-udoo-ros`), Pass 2 verifies `excluded` TODO checks and Cargo/Bun tests locally while leaving `bazel` execution to the macOS `/green` host.
  4. **Docker/LiveKit-container tests (~36 files across 5 crates):** excluded with per-crate TODOs; all non-Docker tests run under Bazel.
  5. **Tauri Desktop (`n10`) & multi-package `test_bins` (`n3 (#1341)`):** `tddy-desktop` builds and tests in dev mode on Bazel (cargo-neutral `build.rs` staging; `tauri build` packaging stays on cargo); `bazel/rust.bzl` gains a Starlark symlink staging directory for multi-package `TDDY_WORKSPACE_BIN_DIR` in `n3 (#1341)`.
- **Exclusions are a grep screen until run** (Lesson 34): `/green` runs every non-Docker planned exclusion once and keeps only proven failures.
- **Rules carried from `#bazel-rust` / `#bazel-rust-2`:** host-only Bazel, no CI job, cargo stays the build of record, never `CARGO_INCREMENTAL=0`, never `--no-verify`, never `#forcemerge` / `#forcebuild`.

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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-daemon-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests (Step 6e — STOP HERE; re-planned 2026-12-25 against updated flat-dependency policy `#1357` @ `cfc7ccc56c`)
- [x] TDD Red — write failing unit/integration tests (n/a: Bazel-layer node; acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and scoped cargo tests (`./test -p <pkg>` where Rust changed) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p <pkg> -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
