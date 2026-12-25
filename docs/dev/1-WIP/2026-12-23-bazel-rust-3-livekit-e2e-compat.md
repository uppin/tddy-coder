# Changeset: Bazel for the Rust crates, streak 3 — build tddy-e2e and tddy-livekit-compat-tests

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — 2 crates (tddy-e2e with unified livekit feature + 24 tests; tddy-livekit-compat-tests lib + placement guard + 25 excluded container suites)
**Snapshot mode:** full
**PR**: [#1344](https://github.com/uppin/tddy-coder/pull/1344) · **Branch**: `feature/bazel-rust-3/livekit-e2e-compat` · **Title**: `build(bazel): build tddy-e2e and tddy-livekit-compat-tests (#bazel-rust-3 6/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-livekit-e2e-compat-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Drops `tddy-e2e` and `tddy-livekit-compat-tests` rows; `n10` claims final deletion.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Completes step 4 (LiveKit test crates on Bazel, container suites excluded per operator decision); `n10` claims final deletion.
- **Code issues:** Neither `tddy-e2e` nor `tddy-livekit-compat-tests` has a `docs/code-issues/` directory (unanalyzed; 0 claimed issues).

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-e2e` (`packages/tddy-e2e`) | `wiring_tests_only` | Moves onto Bazel with **`testonly = True`** on every target (turning its library edges onto `library_for_tests` crates into test-only edges, as `#1357` requires) |
| `tddy-livekit-compat-tests` (`packages/tddy-livekit-compat-tests`) | `wiring_tests_only` | Moves onto Bazel with **`testonly = True`** on every target |

- **Edges added (rule 11):**
  - `//packages/tddy-e2e:*` (`wiring_tests_only`, `testonly = True`) → its existing workspace dependencies (permitted for `wiring_tests_only`, including `library_for_tests` crates because every target of `tddy-e2e` is `testonly = True`).
  - `//packages/tddy-livekit-compat-tests:*` (`wiring_tests_only`, `testonly = True`) → its existing workspace dependencies.
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-e2e` and `tddy-livekit-compat-tests` from `_OFF_BAZEL` to `_ON_BAZEL` (auto-included in `FLAT_DEPENDENCY_PACKAGES`).
- **Allowlist rows:** 0 `waits_for` rows, 0 rows cut, 0 rows added.
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before / after | Test lines before / after | Treatment |
  |---|---|---|---|
  | `tddy-e2e` | 1,033 / 1,033 | 6,681 / 6,681 | none |
  | `tddy-livekit-compat-tests` | 0 / 0 | 5,605 / 5,605 | none |

## Affected packages

- [`tddy-e2e`](../../../packages/tddy-e2e/)
- [`tddy-livekit-compat-tests`](../../../packages/tddy-livekit-compat-tests/)
- Bazel layer: `bazel/acceptance/livekit-e2e-compat.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-livekit-e2e-compat.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-livekit-e2e-compat.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-e2e` (with cargo-unified `crate_features = ["default", "livekit"]`, all 24 integration tests + unit tests, including root script fixtures) and `tddy-livekit-compat-tests` (library + `-unit` + `livekit_test_placement.rs` guard; 25 LiveKit container suites excluded with TODO per operator decision) onto Bazel.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-e2e/BUILD.bazel`: `tddy_rust_crate` with `crate_features = ["default", "livekit"]` (Lesson 15: unified by `tddy-livekit-compat-tests`), `test_bins` for `tddy-coder` (`//packages/tddy-coder-cli:bin-tddy-coder`) and `tddy-demo` (`//packages/tddy-demo`), `test_data` for root scripts (`install`, `web-dev`, `desktop-dev`, `scripts/*` exported in root `BUILD.bazel`), unit + integration tests
- `packages/tddy-livekit-compat-tests/BUILD.bazel`: `tddy_rust_crate` with `test_data = ["//:workspace-cargo-files"]` for `test-livekit_test_placement`, `-unit`, and the 25 LiveKit container suites in `excluded_tests`
- Root `BUILD.bazel`: export any root scripts read by `tddy-e2e` tests, and move `tddy-e2e` and `tddy-livekit-compat-tests` from `_OFF_BAZEL` to `_ON_BAZEL`
- `bazel/acceptance/livekit-e2e-compat.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - Set `testonly = True` on `tddy_rust_crate` in both `packages/tddy-e2e/BUILD.bazel` and `packages/tddy-livekit-compat-tests/BUILD.bazel` (`wiring_tests_only`)
  - Root `BUILD.bazel`: move both crates from `_OFF_BAZEL` to `_ON_BAZEL` (`FLAT_DEPENDENCY_PACKAGES`)
  - Verify `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0

## Boundaries

- Does not run the 25 Docker LiveKit server container tests in `tddy-livekit-compat-tests` under Bazel (operator decision 2026-12-23: excluded with TODO; cargo still runs them)
- Does not touch `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, or `tddy-desktop` (`n5 (#1343)`, `n7`–`n10` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n6 of 10
**Unit:** stack `libwebrtc-livekit` — position 6 of 10 (n1 · n2 · n3 · n4 · n5 · **n6** · n7 · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/session-lifecycle` (`n5 (#1343)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)`; sorted at the back of Wave 3 (0 transitive dependents) behind Wave 3 blocker `n5 (#1343)` (4)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, `//packages/tddy-livekit-testkit` | `tddy-e2e` (under `livekit` feature) and `tddy-livekit-compat-tests` dev-deps | modify `n1 (#1339)`'s Bazel targets |
| `n2 (#1340)` daemon-livekit (`feature/bazel-rust-3/daemon-livekit`) | `//packages/tddy-daemon-livekit` | `tddy-livekit-compat-tests` dev-deps | modify `n2 (#1340)`'s Bazel targets |
| `n3 (#1341)` livekit-clis (`feature/bazel-rust-3/livekit-clis`) | `//packages/tddy-coder-cli` (`bin-tddy-coder`) + multi-package `test_bins` | `tddy-e2e/tests/stdio_remote_control_acceptance.rs` and `tddy-livekit-compat-tests` dev-deps | modify `n3 (#1341)`'s Bazel targets |
| `#1357` flat-dependencies-policy (standalone off `master`) | `tddy_rust_crate(testonly = True)`, `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Sets `testonly = True` on `tddy-e2e` and `tddy-livekit-compat-tests` (`wiring_tests_only`) | omit `testonly = True` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/livekit-e2e-compat.txt`, the acceptance list below
- `docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md` naming all 25 LiveKit server container suites so the runner's `excluded` check passes
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 3 of 6
**Greenable independently:** once `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)` are green: `tddy-e2e` and `tddy-livekit-compat-tests` depend on `tddy-livekit`, `tddy-livekit-testkit`, `tddy-daemon-livekit`, and `tddy-coder-cli` (`n4 (#1342)` and `n5 (#1343)` sit below only because `gh stack` is linear)
**Concurrent with:** `n5 (#1343)` (`session-lifecycle`)
**Blocks:** none (leaf of Wave 3; `n7` sits above it only because `gh stack` is linear)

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
- Wave 3: `n5 (#1343)` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6` above `n5 (#1343)`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-e2e`, `tddy-livekit-compat-tests` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/livekit-e2e-compat.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/session-lifecycle`, `tddy-e2e`, `tddy-livekit-compat-tests` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/livekit-e2e-compat.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-e2e`, `tddy-livekit-compat-tests` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-e2e`](../../../packages/tddy-e2e/) | `True` | — | `default`, `livekit` | `tddy-core`, `tddy-git-exec`, `tddy-livekit`, `tddy-livekit-testkit`, `tddy-rpc`, `tddy-service`, `tddy-stdio`, `tddy-tui`, `tddy-tui-testkit`, `tddy-workflow-recipes` | `tddy-daemon-kernel`, `tddy-supervisor`, `tddy-testing-commons`, `tddy-vm-testkit`, `tddy-workspace-bins` | 24 incl / 0 excl |
| [`tddy-livekit-compat-tests`](../../../packages/tddy-livekit-compat-tests/) | `True` | — | — | — | `tddy-coder`, `tddy-coder-cli`, `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-e2e`, `tddy-host-service`, `tddy-livekit`, `tddy-livekit-testkit`, `tddy-room-client`, `tddy-rpc`, `tddy-service`, `tddy-task`, `tddy-terminal-rpc`, `tddy-testing-commons`, `tddy-tool-engine`, `tddy-tui-testkit`, `tddy-workflow-recipes`, `tddy-workspace-bins` | 1 incl / 25 excl |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/session-lifecycle` (`/pr-stack-rebase`) and confirm predecessor acceptance passes. Confirm `bazel/acceptance/livekit-e2e-compat.txt` fails with missing packages (and `excluded` check passes).
2. [ ] Write `packages/tddy-e2e/BUILD.bazel` (`crate_features = ["default", "livekit"]` per Lesson 15, `test_bins = {"tddy-coder": "//packages/tddy-coder-cli:bin-tddy-coder", "tddy-demo": "//packages/tddy-demo"}`, `test_data` for `//:workspace-cargo-files` + root scripts exported via `exports_files` in root `BUILD.bazel`, including `web-dev`, `desktop-dev`, `release`, `scripts/dev-*.sh` as needed by the script-contract tests).
3. [ ] Write `packages/tddy-livekit-compat-tests/BUILD.bazel` (`dev_deps` only for what `livekit_test_placement.rs` needs — Lesson 18 — `test_data = ["//:workspace-cargo-files"]`, `excluded_tests` for the 25 LiveKit container suites).
4. [ ] Move `tddy-e2e` and `tddy-livekit-compat-tests` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
5. [ ] Run all targets in `bazel/acceptance/livekit-e2e-compat.txt` (Lesson 34: screen all 24 `tddy-e2e` tests — note the 6 `#[ignore]`d VM/sandbox tests compile and pass as ignored like `tddy-vm`; exclude any `tddy-e2e` test only if it fails for a proven non-owned host tool/docker cause and record it in a `tddy-e2e` TODO).
6. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list (Lessons 27, 28). Stress `tddy-e2e` PTY/gRPC tests with `--nocache_test_results --runs_per_test=20`.
7. [ ] Run `scripts/bazel-acceptance.sh bazel/acceptance/livekit-e2e-compat.txt`, then `scripts/bazel-acceptance.sh --all`.
8. [ ] Update cause TODO rows, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] Pass `testonly = True` to `tddy_rust_crate` in both `packages/tddy-e2e/BUILD.bazel` and `packages/tddy-livekit-compat-tests/BUILD.bazel` (required for `wiring_tests_only`, and required by Bazel because `tddy-e2e` depends on `testonly = True` `library_for_tests` crates).
2. [ ] Move both crates from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`.
3. [ ] Verify `scripts/flat-dependencies-check.sh` and `scripts/bazel-acceptance.sh bazel/acceptance/livekit-e2e-compat.txt` exit 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/livekit-e2e-compat.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/livekit-e2e-compat.txt` (`2 build`, `27 test`, `25 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 1 new crate TODO file(s)); every target crate (`packages/tddy-e2e`, `packages/tddy-livekit-compat-tests`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/livekit-e2e-compat.txt`:

```
# build(bazel): build tddy-e2e and tddy-livekit-compat-tests (#bazel-rust-3 6/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/livekit-e2e-compat.txt
build //packages/tddy-e2e:tddy-e2e
test  //packages/tddy-e2e:tddy-e2e-unit
test  //packages/tddy-e2e:test-askpass_helper_shipping
test  //packages/tddy-e2e:test-clone_helper_shipping
test  //packages/tddy-e2e:test-desktop_dev_script
test  //packages/tddy-e2e:test-dev_livekit_script
test  //packages/tddy-e2e:test-dev_process_script
test  //packages/tddy-e2e:test-dev_runtime_binaries
test  //packages/tddy-e2e:test-grpc_clarification
test  //packages/tddy-e2e:test-grpc_concurrent_resize
test  //packages/tddy-e2e:test-grpc_full_workflow
test  //packages/tddy-e2e:test-grpc_reconnect_acceptance
test  //packages/tddy-e2e:test-grpc_terminal_rpc
test  //packages/tddy-e2e:test-install_script
test  //packages/tddy-e2e:test-install_supervisor
test  //packages/tddy-e2e:test-pty_clarification
test  //packages/tddy-e2e:test-pty_full_workflow
test  //packages/tddy-e2e:test-rpc_frontend_resize
test  //packages/tddy-e2e:test-sandbox_runner_shipping_acceptance
test  //packages/tddy-e2e:test-stdio_remote_control_acceptance
test  //packages/tddy-e2e:test-virtual_tui_sessions
test  //packages/tddy-e2e:test-virtual_tui_snapshot
test  //packages/tddy-e2e:test-web_dev_script
test  //packages/tddy-e2e:test-tddy_image_chain_acceptance
test  //packages/tddy-e2e:test-vm_cgroups_acceptance
test  //packages/tddy-e2e:test-vm_workspace_tool_sandbox_acceptance
build //packages/tddy-livekit-compat-tests:tddy-livekit-compat-tests
test  //packages/tddy-livekit-compat-tests:tddy-livekit-compat-tests-unit
test  //packages/tddy-livekit-compat-tests:test-livekit_test_placement
excluded packages/tddy-livekit-compat-tests/tests/acp_session_livekit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/broadcast_and_room_metadata.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/coder_publishes_session_metadata_to_participant.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/coder_serves_connection_service_from_participant.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/common_room_duplicate_identity_repro.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/common_room_integration_status.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/common_room_rpc_participant_rejoin_repro.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/common_room_set_metadata_handshake_repro.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/failed_join_signalling.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/forward_to_peer_shared_registry.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/forwarded_rpc_is_stamped_by_the_receiver.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/livekit_integration_status.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/livekit_peer_daemons_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/livekit_terminal_rpc.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/participant_metadata_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/room_connector.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/room_roster_livekit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/rpc_client_factory.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/rpc_scenarios.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/rpc_three_participant_forward.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/session_room_livekit_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/terminal_service_livekit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/token_generation_livekit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/token_service_livekit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
excluded packages/tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md
```

### Initially screened excluded tests

- `packages/tddy-livekit-compat-tests/tests/acp_session_livekit.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/broadcast_and_room_metadata.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/coder_publishes_session_metadata_to_participant.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/coder_serves_connection_service_from_participant.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/common_room_duplicate_identity_repro.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/common_room_integration_status.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/common_room_rpc_participant_rejoin_repro.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/common_room_set_metadata_handshake_repro.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/failed_join_signalling.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/forward_to_peer_shared_registry.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/forwarded_rpc_is_stamped_by_the_receiver.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/livekit_integration_status.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/livekit_peer_daemons_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/livekit_terminal_rpc.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/participant_metadata_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/room_connector.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/room_roster_livekit.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/rpc_client_factory.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/rpc_scenarios.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/rpc_three_participant_forward.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/session_room_livekit_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/terminal_service_livekit.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/token_generation_livekit.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/token_service_livekit.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)
- `packages/tddy-livekit-compat-tests/tests/webrtc_runtime_bounded.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-compat-tests.md`)

### Links revised in pass 2

- **No link changed** for `n6 (#1344)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4 (#1342)` and `n6` inside Waves 2 and 3.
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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-livekit-e2e-compat-initial-discovery.md`)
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
