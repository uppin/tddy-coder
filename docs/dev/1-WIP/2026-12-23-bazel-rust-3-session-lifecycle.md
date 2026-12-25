# Changeset: Bazel for the Rust crates, streak 3 — build tddy-session-lifecycle with Bazel

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — large crate (51 ws deps, 15 ws dev-deps, 143 integration tests + unit), re-enables tests in tddy-tool-engine and tddy-worktree-service
**Snapshot mode:** full
**PR**: [#1343](https://github.com/uppin/tddy-coder/pull/1343) · **Branch**: `feature/bazel-rust-3/session-lifecycle` · **Title**: `build(bazel): build tddy-session-lifecycle with Bazel (#bazel-rust-3 5/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-session-lifecycle-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-tool-engine.md`](../todo/2026-12-22-bazel-tests-tddy-tool-engine.md) — **⚠ DURING**: Re-enables `tests/tool_engine_acceptance.rs` by adding `//packages/tddy-session-lifecycle` to `tddy-tool-engine`'s `dev_deps`; narrows TODO (`rg`, `ssh`, web fixtures remain).
- [`2026-12-22-bazel-tests-tddy-worktree-service.md`](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md) — **⚠ DURING**: Re-enables `tests/branch_owner_unit.rs` and `tests/remote_git_relay_acceptance.rs`; narrows TODO (`remote_git_livekit_acceptance.rs` needs Docker, `remote_git_ssh_serve_acceptance.rs` needs `git-stub-remotes`, `target_worktree_*` need `tmux`).
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Updates progress on step 3; `n10` claims final deletion.
- **Code issues:** `packages/tddy-session-lifecycle/docs/code-issues/` has 3 unclaimed code-shape findings (`complexity-daemon-rpc-handler-handle-rpc.md`, `oversized-file-svc-session-lifecycle-ports.md`, `oversized-file-test-util.md`) — unrelated to adding Bazel files.

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 2, 5, 6, 7, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-session-lifecycle` (`packages/tddy-session-lifecycle`) | `deep_module` | Moves onto Bazel; gains `//packages/tddy-session-lifecycle/api`; **cuts forbidden production edge `tddy-session-lifecycle` → `tddy-test-hosts`**; cuts `P283`, `P301`, `P307` |
| `//packages/tddy-session-lifecycle/api` | `interface` (by name) | New `:api` subpackage: `SessionHandler`, `SessionError`, `DaemonRpcFamilies`, `WorkQueueHandler`, and event-stream type aliases |
| `tddy-session-lifecycle/whole/tools-cli-tests` (`packages/tddy-session-lifecycle/whole/tools-cli-tests`, Cargo `tddy-session-lifecycle-whole-tools-cli-tests`) | `wiring_tests_only` (new part, **`testonly = True`**) | Holds the 3 wiring-level tests that need `tddy-tools-cli` (`wiring`), `tddy-coder`, or `tddy-session-sync`: `cli_spec_features_acceptance.rs`, `tool_session_host_socket.rs`, and `session_sync_livekit_acceptance.rs` (kept excluded on existing TODO) |
| `tddy-test-hosts` (`packages/tddy-test-hosts`) | `library_for_tests` (`testonly = True` in `#1357`) | Moves from `[dependencies]` to `[dev-dependencies]` of `tddy-session-lifecycle` (production edge cut!) |
| `tddy-tool-engine` (`packages/tddy-tool-engine`) | `deep_module` | Re-enables `test-tool_engine_acceptance`; `dev_deps` on `//packages/tddy-session-lifecycle` matches `T44` |
| `tddy-worktree-service` (`packages/tddy-worktree-service`) | `deep_module` | Re-enables `test-branch_owner_unit` and `test-remote_git_relay_acceptance`; `dev_deps` on `//packages/tddy-session-lifecycle` matches `T55` |
| `tddy-model-registry` (`packages/tddy-model-registry`) | `deep_module` | Adds `dev_deps` on `//packages/tddy-session-lifecycle` so existing row `T22` matches a live Bazel edge (`model_registry_service_acceptance.rs` itself re-enables in `#1347` when `tddy-model-registry` → `tddy-daemon` is cut) |

- **Forbidden edge cut (1 of 3 wave-3 "edges no row may hold"):**
  - **`tddy-session-lifecycle` → `tddy-test-hosts` (production `pub mod test_util`):** `src/test_util.rs:139` (`coding_agents_with_binaries_over`) is the only production-compiled caller of `tddy_test_hosts::a_tool_host()`. Once `#1357` sets `testonly = True` on `tddy-test-hosts`, Bazel itself refuses a non-`testonly` `rust_library` depending on it.
  - **Fix:** Move `tddy-test-hosts` from `[dependencies]` to `[dev-dependencies]` in `packages/tddy-session-lifecycle/Cargo.toml` (and `dev_deps` only in `BUILD.bazel`, which is permitted for a `library_for_tests`). Change `test_util::coding_agents_with_binaries_over` to accept a `ToolHost` factory (`impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions::tool::ToolHost>`) — keeping a `#[cfg(test)]` convenience wrapper for `tddy-session-lifecycle`'s unit tests and a thin 6-line `coding_agents_with_binaries` helper in `tddy-session-lifecycle/tests/support/`, `tddy-daemon-rpc/tests/support/`, and `tddy-daemon/tests/support/` that passes `tddy_test_hosts::a_tool_host().with_envs(env).build()`. Zero feature flags, zero duplicated `AToolHost`, Cargo and Bazel identical.
- **Hidden forbidden edge prevented (`tddy-session-lifecycle` → `tddy-tools-cli` via `test_bins`):**
  - `tddy-tools-cli` is a `wiring` node, so `packages/tddy-session-lifecycle` (`deep_module`) **must not** place `//packages/tddy-tools-cli` in `test_bins` (`guard_test` rejects `deep_module` → `wiring`, even in tests).
  - Audit showed only ONE integration test (`tests/cli_spec_features_acceptance.rs`, calling `STUB_SUBMIT`) executes the real `tddy-tools` binary; all other `tddy-session-lifecycle` test helpers only symlink an executable `tddy-tools` into `stub_bin/` for PATH resolution. Moving `cli_spec_features_acceptance.rs` to `packages/tddy-session-lifecycle/whole/tools-cli-tests/` (`wiring_tests_only`, `testonly = True`, which legally has `test_bins = {"tddy-tools": "//packages/tddy-tools-cli:tddy-tools-cli"}`) and using a stub executable script (`#!/bin/sh
exit 0`) in the remaining `tddy-session-lifecycle` helpers keeps `packages/tddy-session-lifecycle/BUILD.bazel` `test_bins` strictly to `library_for_tests` targets (`tddy-acp-stub`, `tddy-demo-tui`).
- **Edges added (rule 11):**
  - `//packages/tddy-session-lifecycle:tddy-session-lifecycle` → `//packages/tddy-session-lifecycle/api` (own interface)
  - `//packages/tddy-session-lifecycle/api:api` → `//packages/tddy-rpc`, `//packages/tddy-workflow`, `//packages/tddy-daemon-extensions` (libraries and contracts only — `//packages/tddy-fs` dropped because `#1357` reclassified `tddy-fs` to `deep_module`)
  - `//packages/tddy-session-lifecycle/whole/tools-cli-tests:*` (`wiring_tests_only`, `testonly = True`) → `//packages/tddy-session-lifecycle`, `//packages/tddy-coder`, `//packages/tddy-session-sync`, `//packages/tddy-tools-cli` (via `test_bins`)
  - `//packages/tddy-{model-registry,tool-engine,worktree-service}:*` (tests) → `//packages/tddy-session-lifecycle` (existing rows `T22`, `T44`, `T55`, `waits_for` cleared)
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-session-lifecycle` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-session-lifecycle/api"` and `"tddy-session-lifecycle/whole/tools-cli-tests"` (plus `workspace-cargo-files` entry, root `Cargo.toml` `members`, `crates.json` row, and `README.md` for the new `whole/tools-cli-tests` part).
- **Allowlist rows cut (3 rows + 3 `MAY_STAY` lines deleted in `tools/flat-dependencies/guard_test.py`):**
  - `P301` (`tddy-session-lifecycle` → `tddy-semantic-index`) — dead dependency (0 refs in `src/` and `tests/`); delete from `Cargo.toml` and omit from `BUILD.bazel`.
  - `P283` (`tddy-session-lifecycle` → `tddy-coder`) — 0 refs in `src/`; only `tests/tool_session_host_socket.rs` uses it; moving that test into `whole/tools-cli-tests` deletes `tddy-coder` from `tddy-session-lifecycle` completely.
  - `P307` (`tddy-session-lifecycle` → `tddy-session-sync`) — 0 refs in `src/`; only `tests/session_sync_livekit_acceptance.rs` (already excluded on Docker TODO) uses it; moving that test into `whole/tools-cli-tests` deletes `tddy-session-sync` from `tddy-session-lifecycle` completely.
  - *(Note on `P287` `tddy-session-lifecycle` → `tddy-credentials`: tests use `CredentialStore`, `SecretString`, `SessionVaults` beyond `#1357`'s `AccountId`/`ProviderId` in `tddy-credentials/api`, and moving a `P` row to `dev_deps` without a `T` row is forbidden by `guard_test`, so `P287` stays active without `waits_for`.)*
- **Remaining `waits_for: "#1343"` rows cleared (44 rows stay active without `waits_for`):** `P279`–`P282`, `P284`–`P300`, `P302`–`P306`, `P308`–`P316` (35 `P`), `T22`, `T30`–`T35`, `T44`, `T55` (9 `T`; `T34` `tddy-sandbox-cgroups` is matched on both Linux and macOS because `genquery` sees all `select()` branches).
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** (beyond the 44 pre-existing allowlisted rows moving onto Bazel) and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before | Production lines after | Test lines before / after | Treatment |
  |---|---|---|---|---|
  | `tddy-session-lifecycle` | **18,982** (over limit) | **~18,860** (+ `:api` ~120) | **54,253** / **~52,500** (+ `whole/tools-cli-tests` ~1,750) | **none** (Bazel move + `:api` & `whole/tools-cli-tests` extraction shrink both counts and add 0 net lines; full module split order is tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md` — **Operator Step 6e (2026-12-25): `none` ACCEPTED**) |
  | `tddy-tool-engine` | **11,774** (over limit) | **11,774** (unchanged) | **10,548** / 10,548 | **none** (`BUILD.bazel` re-enable only; 0 Rust lines added) |
  | `tddy-worktree-service` | 5,827 | 5,827 | 7,194 / 7,194 | none |
  | `tddy-model-registry` | 2,464 | 2,464 | 3,402 / 3,402 | none |

- **Alignment note — `#1357` stateful-library reclassification (2026-12-25; do not re-plan yet — align after `#1357`'s new head lands):**
  - `#1357` (`66ac53d02`) appended **9 new rows** with `waits_for: "#1343"` (all real refs; keep and clear `waits_for` at green): **`P526`** (`tddy-actions`), **`P527`** (`tddy-fs`), **`P528`** (`tddy-git-exec`), **`P529`** (`tddy-metrics`), **`P530`** (`tddy-sandbox`), **`P531`** (`tddy-stdio`), **`P532`** (`tddy-task`), **`P594`** (`tddy-process-capture`), and **`T73`** (`tddy-usage`). Existing `P283`/`P301`/`P307` cuts are unchanged. Note: `#1358` (Split PR 1) lands before `#1357` and already cuts `tddy-session-lifecycle` → `tddy-test-hosts` via operator Q4 closure injection.
  - **`:api` fix applied above:** dropped `//packages/tddy-fs` from `//packages/tddy-session-lifecycle/api` so the interface depends only on libraries and contracts (`tddy-rpc`, `tddy-workflow`, `tddy-daemon-extensions`).
  - **Watch item for Q4 closure injection:** `tddy-session-lifecycle` already depends on `tddy-actions` (covered by the appended `P` row), while `tddy-test-hosts` (`library_for_tests`) → `tddy-actions` (`deep_module`) is an already-on-Bazel edge to align with `#1357`'s pre-landing split PR.

## Affected packages

- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/)
- Bazel layer: `bazel/acceptance/session-lifecycle.txt`, root `BUILD.bazel`, `packages/tddy-tool-engine/BUILD.bazel`, `packages/tddy-worktree-service/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-session-lifecycle.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-session-lifecycle.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-session-lifecycle` (51 workspace deps, 143 integration tests + unit tests) onto Bazel with its full `dev_deps` and `test_bins`, and re-enable the already-on-Bazel tests waiting on it in `tddy-tool-engine` (`tool_engine_acceptance.rs`) and `tddy-worktree-service` (`branch_owner_unit.rs`, `remote_git_relay_acceptance.rs`).

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-session-lifecycle/BUILD.bazel`: `tddy_rust_crate` with all 51 workspace deps, all 14–15 dev-deps (`tddy-sandbox-cgroups` selected on `@platforms//os:linux`), `test_bins` for `tddy-tools`, `tddy-acp-stub`, `tddy-demo-tui`, `test_data` as needed (`//:workspace-cargo-files`, sibling fixtures), unit tests + non-excluded integration tests
- Root `BUILD.bazel`: move `tddy-session-lifecycle` from `_OFF_BAZEL` to `_ON_BAZEL`
- Re-enable `tddy-tool-engine/tests/tool_engine_acceptance.rs` and `tddy-worktree-service/tests/{branch_owner_unit,remote_git_relay_acceptance}.rs`, removing their old `excluded` lines from `bazel/acceptance/daemon-kernel.txt` and narrowing their TODOs
- `bazel/acceptance/session-lifecycle.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md` (recording the final screened excluded tests: Docker LiveKit container, nested seatbelt, host `tmux`/`ssh-keygen`, or `tddy-daemon` binary)

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - **Cut forbidden edge `tddy-session-lifecycle` → `tddy-test-hosts` (production):** move `tddy-test-hosts` to `[dev-dependencies]` and parameterise `test_util::coding_agents_with_binaries_over` over a `ToolHost` builder (with thin test helpers in `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon` tests)
  - `packages/tddy-session-lifecycle/api/` (`BUILD.bazel` via `tddy_rust_api`, `lib.rs`, `mod.rs`) re-exported via `mod _api_dispatch` (`has_api = True`)
  - New `wiring_tests_only` (`testonly = True`) part `packages/tddy-session-lifecycle/whole/tools-cli-tests/` holding `cli_spec_features_acceptance.rs`, `tool_session_host_socket.rs`, and `session_sync_livekit_acceptance.rs` (avoiding `deep_module` → `wiring` `test_bins` edge to `tddy-tools-cli` and cutting `P283` and `P307`)
  - Remove dead `tddy-semantic-index` (`P301`), `tddy-coder` (`P283`), `tddy-session-sync` (`P307`) from `packages/tddy-session-lifecycle/Cargo.toml` and `BUILD.bazel`; replace PATH-only `tddy-tools` symlinks in remaining `tddy-session-lifecycle` test helpers with a stub script (`#!/bin/sh\nexit 0`); keep `packages/tddy-session-lifecycle/BUILD.bazel` `test_bins` strictly to `library_for_tests` (`tddy-acp-stub`, `tddy-demo-tui`)
  - Add `//packages/tddy-session-lifecycle` to `packages/tddy-model-registry/BUILD.bazel` `dev_deps` so `T22` matches a live Bazel edge
  - Update root `Cargo.toml`, `crates.json`, root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES`, `workspace-cargo-files`), `allowlist.json` & `guard_test.py` (`MAY_STAY`: delete `P283`, `P301`, `P307`; clear `waits_for: "#1343"` on 44 rows)
  - Verify `scripts/flat-dependencies-check.sh` exits 0

## Boundaries

- Does not run Docker LiveKit container tests (`session_room_acceptance.rs`, `session_sync_livekit_acceptance.rs`) or nested seatbelt / host-`tmux` / host-`ssh-keygen` tests under Bazel — leaves them excluded with proven causes in `2026-12-22-bazel-tests-tddy-session-lifecycle.md`
- Does not move `tddy-daemon-rpc`, `tddy-telegram-control`, or `tddy-daemon` (`n7`, `n8`, `n9` own them)
- Does not re-enable `tddy-worktree-service/tests/remote_git_livekit_acceptance.rs` (requires Docker LiveKit container)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n5 of 10
**Unit:** stack `libwebrtc-livekit` — position 5 of 10 (n1 · n2 · n3 · n4 · **n5** · n6 · n7 · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/screenshare-bridges` (`n4 (#1342)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** consumes `n1 (#1339)` (`tddy-livekit`, `tddy-livekit-testkit`), `n2 (#1340)` (`tddy-daemon-livekit`), and `n3 (#1341)` (`tddy-tools-cli` + multi-package `test_bins`); leads Wave 3 with 4 transitive dependents

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, `//packages/tddy-livekit-testkit` | `tddy-session-lifecycle` dev-deps | modify `n1 (#1339)`'s Bazel targets or libwebrtc annotation |
| `n2 (#1340)` daemon-livekit (`feature/bazel-rust-3/daemon-livekit`) | `//packages/tddy-daemon-livekit` | `tddy-session-lifecycle` dev-deps (7 integration tests) | modify `n2 (#1340)`'s Bazel targets |
| `n3 (#1341)` livekit-clis (`feature/bazel-rust-3/livekit-clis`) | `//packages/tddy-tools-cli` + multi-package `test_bins` staging dir | 6 `tests/*_support/mod.rs` modules invoke `tddy-tools` alongside `tddy-acp-stub` / `tddy-demo-tui` | modify `bazel/bin_dir.bzl` or `tddy-tools-cli/BUILD.bazel` |
| `#1357` flat-dependencies-policy (standalone off `master`) | `tddy_rust_api`, `has_api`, `testonly = True` on `tddy-test-hosts`, `whole/` convention, `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Cuts forbidden edge `tddy-session-lifecycle` → `tddy-test-hosts`, adds `:api` and `whole/tools-cli-tests`, deletes `P283`/`P301`/`P307` + `MAY_STAY` | add `tddy-tools-cli` to `tddy-session-lifecycle`'s `test_bins` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/session-lifecycle.txt`, the acceptance list below
- `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md` listing the initially screened excluded files (Docker LiveKit container, nested seatbelt, host `tmux`/`ssh-keygen`) so the runner's `excluded` check passes
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 3 of 6
**Greenable independently:** once `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)` are green: its dev-dependencies use `tddy-livekit`, `tddy-livekit-testkit`, `tddy-daemon-livekit`, and its 6 support modules use the `tddy-tools` binary (`n4 (#1342)` sits below only because `gh stack` is linear)
**Concurrent with:** `n6` (`livekit-e2e-compat`)
**Blocks:** `n7` (`daemon-rpc`), `n8` (`telegram-control`), `n9` (`daemon`), `n10` (`tauri-desktop`)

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
- Wave 3: `n5` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6` above `n5`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-session-lifecycle` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/session-lifecycle.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/screenshare-bridges`, `tddy-session-lifecycle` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-session-lifecycle` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/) | `True` | — | — | `tddy-accounts`, `tddy-actions`, `tddy-agent-launch`, `tddy-automations`, `tddy-cli-sessions`, `tddy-coder`, `tddy-coding-agent-specs`, `tddy-coding-subagent`, `tddy-connectrpc`, `tddy-core`, `tddy-credentials`, `tddy-daemon-auth`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-demo-vm-service`, `tddy-discovery`, `tddy-fs`, `tddy-git-exec`, `tddy-github`, `tddy-github-inbox`, `tddy-host-service`, `tddy-metrics`, `tddy-metrics-store`, `tddy-model-registry`, `tddy-process-capture`, `tddy-projects`, `tddy-remote-shell`, `tddy-rpc`, `tddy-sandbox`, `tddy-sandbox-runner`, `tddy-semantic-index`, `tddy-service`, `tddy-session-activity`, `tddy-session-agents`, `tddy-session-files`, `tddy-session-split`, `tddy-session-sync`, `tddy-spawn`, `tddy-ssh-key`, `tddy-stdio`, `tddy-subagent-worktree`, `tddy-supervisor`, `tddy-task`, `tddy-terminal-rpc`, `tddy-test-hosts`, `tddy-tool-engine`, `tddy-work-queue`, `tddy-workflow`, `tddy-workflow-recipes`, `tddy-worktree-service` | `tddy-changeset`, `tddy-daemon-livekit`, `tddy-fs`, `tddy-github`, `tddy-host-roster`, `tddy-livekit`, `tddy-livekit-testkit`, `tddy-remote-shell`, `tddy-sandbox-cgroups@cfg(target_os = "linux")`, `tddy-sandbox-fixtures`, `tddy-session-tool-client`, `tddy-supervisor`, `tddy-testing-commons`, `tddy-usage`, `tddy-workspace-bins` | 130 incl / 13 excl |

#### Re-enabled tests in already-on-Bazel crates (Lesson 38)

| Crate | Target re-enabled | Previously excluded in | TODO |
|---|---|---|---|
| `tddy-tool-engine` | `test  //packages/tddy-tool-engine:test-tool_engine_acceptance` | bazel/acceptance/daemon-kernel.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tool-engine.md` |
| `tddy-worktree-service` | `test  //packages/tddy-worktree-service:test-branch_owner_unit` | bazel/acceptance/daemon-kernel.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |
| `tddy-worktree-service` | `test  //packages/tddy-worktree-service:test-remote_git_relay_acceptance` | bazel/acceptance/daemon-kernel.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/screenshare-bridges` (`/pr-stack-rebase`) and confirm predecessor acceptance passes. Confirm `bazel/acceptance/session-lifecycle.txt` fails with missing `//packages/tddy-session-lifecycle`.
2. [ ] Write `packages/tddy-session-lifecycle/BUILD.bazel` (all 51 workspace `deps`, `dev_deps` with `select({"@platforms//os:linux": ["//packages/tddy-sandbox-cgroups"], "//conditions:default": []})`, `test_bins` for `tddy-tools`, `tddy-acp-stub`, `tddy-demo-tui`, `test_data` for any sibling fixtures/configs read via `CARGO_MANIFEST_DIR/..`).
3. [ ] Move `tddy-session-lifecycle` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Screen all 143 integration tests + `-unit` in batches (Lesson 34: test every non-Docker file before excluding it; note `tddy-session-lifecycle` tests that need the `tddy-daemon` binary stay excluded until `n9` or get re-enabled in `n9`; use `bazel run` per Lesson 51 to distinguish sandbox vs test causes). Rewrite `2026-12-22-bazel-tests-tddy-session-lifecycle.md` and `bazel/acceptance/session-lifecycle.txt` to the final proven set.
5. [ ] Re-enable `tddy-tool-engine/tests/tool_engine_acceptance.rs` and `tddy-worktree-service/tests/{branch_owner_unit,remote_git_relay_acceptance}.rs`, updating their `BUILD.bazel`, `bazel/acceptance/daemon-kernel.txt`, and TODO files (Lesson 38).
6. [ ] Diff `bazel query 'kind(rust_test, //packages/tddy-session-lifecycle:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-session-lifecycle` (Lesson 13).
7. [ ] Stress newly enabled spawn/temp-dir tests with `--nocache_test_results --runs_per_test=20`; run `scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt`, then `scripts/bazel-acceptance.sh --all`.
8. [ ] Update cause TODO rows, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run scoped `./test -p tddy-session-lifecycle` if any Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] **Cut forbidden edge `tddy-session-lifecycle` → `tddy-test-hosts`:** move `tddy-test-hosts` from `[dependencies]` to `[dev-dependencies]` in `packages/tddy-session-lifecycle/Cargo.toml`; update `src/test_util.rs::coding_agents_with_binaries_over` to take a `ToolHost` factory (`impl FnOnce(Vec<(String, String)>) -> Arc<dyn tddy_actions::tool::ToolHost>`); add thin test helpers passing `tddy_test_hosts::a_tool_host().with_envs(env).build()` in `tddy-session-lifecycle/tests/support/`, `tddy-daemon-rpc/tests/support/`, and `tddy-daemon/tests/support/` (and `tddy-test-hosts` in `[dev-dependencies]` of `tddy-daemon-rpc` and `tddy-daemon` if absent). Verify scoped cargo tests for callers.
2. [ ] Create `packages/tddy-session-lifecycle/api/{BUILD.bazel,lib.rs,mod.rs}` (`SessionHandler`, `SessionError`, `DaemonRpcFamilies`, `WorkQueueHandler`, event stream aliases; deps libraries/contracts only) and wire `mod _api_dispatch` + `has_api = True`.
3. [ ] Create `wiring_tests_only` (`testonly = True`) part `packages/tddy-session-lifecycle/whole/tools-cli-tests/` (`Cargo.toml`, `BUILD.bazel`, `README.md`), moving `tests/cli_spec_features_acceptance.rs`, `tests/tool_session_host_socket.rs`, and `tests/session_sync_livekit_acceptance.rs` (kept excluded on `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`, updating the path in both the TODO and `bazel/acceptance/session-lifecycle.txt`). Register in root `Cargo.toml` `members`, `crates.json`, and root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES`, `workspace-cargo-files`).
4. [ ] Remove `tddy-semantic-index` (`P301`), `tddy-coder` (`P283`), and `tddy-session-sync` (`P307`) from `packages/tddy-session-lifecycle/Cargo.toml` and `BUILD.bazel`. Replace PATH-only `tddy_tools_binary()` symlinks in the remaining `tddy-session-lifecycle` test helpers with an executable stub script (`#!/bin/sh\nexit 0`), and keep `packages/tddy-session-lifecycle/BUILD.bazel` `test_bins` strictly to `library_for_tests` (`tddy-acp-stub`, `tddy-demo-tui`) — never `//packages/tddy-tools-cli` (`wiring`).
5. [ ] Add `//packages/tddy-session-lifecycle` to `dev_deps` of `tddy-model-registry` (`T22`), `tddy-tool-engine` (`T44`), and `tddy-worktree-service` (`T55`).
6. [ ] Update root `BUILD.bazel`: move `tddy-session-lifecycle` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-session-lifecycle/api"` and `"tddy-session-lifecycle/whole/tools-cli-tests"` to `FLAT_DEPENDENCY_PACKAGES`.
7. [ ] Update `tools/flat-dependencies/allowlist.json` and `MAY_STAY` in `guard_test.py`: delete `P283`, `P301`, `P307` and strip `"waits_for": "#1343"` from the remaining 44 rows (`P279`–`P282`, `P284`–`P300`, `P302`–`P306`, `P308`–`P316`, `T22`, `T30`–`T35`, `T44`, `T55`).
8. [ ] Verify `scripts/flat-dependencies-check.sh` exits 0 and `scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt` exits 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/session-lifecycle.txt` (`1 build`, `134 test`, `13 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 1 new crate TODO file(s)); every target crate (`packages/tddy-session-lifecycle`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/session-lifecycle.txt`:

```
# build(bazel): build tddy-session-lifecycle with Bazel (#bazel-rust-3 5/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt
build //packages/tddy-session-lifecycle:tddy-session-lifecycle
test  //packages/tddy-session-lifecycle:tddy-session-lifecycle-unit
test  //packages/tddy-session-lifecycle:test-acceptance_daemon
test  //packages/tddy-session-lifecycle:test-acp_agents_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-agent_activity_stamping_acceptance
test  //packages/tddy-session-lifecycle:test-agent_capture_notification
test  //packages/tddy-session-lifecycle:test-agent_run_record_acceptance
test  //packages/tddy-session-lifecycle:test-agent_session_status_inference_acceptance
test  //packages/tddy-session-lifecycle:test-agent_terminal_history_recording_acceptance
test  //packages/tddy-session-lifecycle:test-agent_terminal_recording_launch_acceptance
test  //packages/tddy-session-lifecycle:test-agent_terminal_tabs_acceptance
test  //packages/tddy-session-lifecycle:test-agent_tool_socket_per_user_acceptance
test  //packages/tddy-session-lifecycle:test-antigravity_hooks_acceptance
test  //packages/tddy-session-lifecycle:test-antigravity_managed_acceptance
test  //packages/tddy-session-lifecycle:test-antigravity_orchestrator_acceptance
test  //packages/tddy-session-lifecycle:test-background_vault_reads_never_prompt_acceptance
test  //packages/tddy-session-lifecycle:test-child_back_channel_launch_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_fullscreen_renderer
test  //packages/tddy-session-lifecycle:test-claude_cli_jail_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_participant_metadata_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_permission_mode_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_session_acceptance
test  //packages/tddy-session-lifecycle:test-claude_cli_tmux_reattach_acceptance
test  //packages/tddy-session-lifecycle:test-cli_harness_tmux_acceptance
test  //packages/tddy-session-lifecycle:test-cli_spec_features_acceptance
test  //packages/tddy-session-lifecycle:test-close_target_session
test  //packages/tddy-session-lifecycle:test-coder_target_session_acceptance
test  //packages/tddy-session-lifecycle:test-context_rpc_session_scope_acceptance
test  //packages/tddy-session-lifecycle:test-context_sync_acceptance
test  //packages/tddy-session-lifecycle:test-cursor_cli_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-cursor_cli_hooks_acceptance
test  //packages/tddy-session-lifecycle:test-cursor_cli_resume_chat_acceptance
test  //packages/tddy-session-lifecycle:test-cursor_cli_session_acceptance
test  //packages/tddy-session-lifecycle:test-delete_session_escalation
test  //packages/tddy-session-lifecycle:test-derived_host_start_acceptance
test  //packages/tddy-session-lifecycle:test-dormant_session_tabs_acceptance
test  //packages/tddy-session-lifecycle:test-effective_spawn_branch_acceptance
test  //packages/tddy-session-lifecycle:test-ensure_project_home_session_acceptance
test  //packages/tddy-session-lifecycle:test-ensure_project_home_session_replace_edges
test  //packages/tddy-session-lifecycle:test-freeze_watchdog
test  //packages/tddy-session-lifecycle:test-fs_port
test  //packages/tddy-session-lifecycle:test-harness_clis_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-headless_claude_subagent_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-headless_subagents_from_spec_acceptance
test  //packages/tddy-session-lifecycle:test-host_coding_agents
test  //packages/tddy-session-lifecycle:test-host_launch_one_call_start_acceptance
test  //packages/tddy-session-lifecycle:test-host_without_integrations
test  //packages/tddy-session-lifecycle:test-launcher_names_no_agent
test  //packages/tddy-session-lifecycle:test-list_sessions_enriched
test  //packages/tddy-session-lifecycle:test-list_sessions_managed_codebase_acceptance
test  //packages/tddy-session-lifecycle:test-local_session_owner_subject
test  //packages/tddy-session-lifecycle:test-managed_codebase_workflow_acceptance
test  //packages/tddy-session-lifecycle:test-managed_workflow_github_token
test  //packages/tddy-session-lifecycle:test-managed_workflow_transition
test  //packages/tddy-session-lifecycle:test-no_agent_name_gates
test  //packages/tddy-session-lifecycle:test-opencode_cli_session
test  //packages/tddy-session-lifecycle:test-operator_session_starter_unit
test  //packages/tddy-session-lifecycle:test-orchestrator_session_acceptance
test  //packages/tddy-session-lifecycle:test-orchestrator_target_start_acceptance
test  //packages/tddy-session-lifecycle:test-passphrase_notices_acceptance
test  //packages/tddy-session-lifecycle:test-pr_stack_spawn_args
test  //packages/tddy-session-lifecycle:test-refused_delete_keeps_the_session_acceptance
test  //packages/tddy-session-lifecycle:test-remote_hooks_session_acceptance
test  //packages/tddy-session-lifecycle:test-remote_managed_worktree_acceptance
test  //packages/tddy-session-lifecycle:test-remote_target_session_acceptance
test  //packages/tddy-session-lifecycle:test-resume_session_requires_a_recorded_tool_path
test  //packages/tddy-session-lifecycle:test-rpc_families_port_acceptance
test  //packages/tddy-session-lifecycle:test-sandbox_agent_tab_acceptance
test  //packages/tddy-session-lifecycle:test-sandbox_shell_tab_acceptance
test  //packages/tddy-session-lifecycle:test-sandbox_shell_tab_jail_linux
test  //packages/tddy-session-lifecycle:test-sandbox_shutdown_acceptance
test  //packages/tddy-session-lifecycle:test-sandbox_terminal_parity_acceptance
test  //packages/tddy-session-lifecycle:test-sandboxed_claude_cli_acceptance
test  //packages/tddy-session-lifecycle:test-sandboxed_claude_launch_baseline
test  //packages/tddy-session-lifecycle:test-sandboxed_cli_harness_acceptance
test  //packages/tddy-session-lifecycle:test-sandboxed_codebase_lifecycle_acceptance
test  //packages/tddy-session-lifecycle:test-sandboxed_codebase_placement_acceptance
test  //packages/tddy-session-lifecycle:test-sandboxed_cursor_cli_acceptance
test  //packages/tddy-session-lifecycle:test-session_attach_staging_scope_acceptance
test  //packages/tddy-session-lifecycle:test-session_branch_conflict_acceptance
test  //packages/tddy-session-lifecycle:test-session_ended_notification_acceptance
test  //packages/tddy-session-lifecycle:test-session_file_upload_rpc
test  //packages/tddy-session-lifecycle:test-session_files_service_acceptance
test  //packages/tddy-session-lifecycle:test-session_list_starts_acceptance
test  //packages/tddy-session-lifecycle:test-session_liveness_acceptance
test  //packages/tddy-session-lifecycle:test-session_notification_bus_unit
test  //packages/tddy-session-lifecycle:test-session_notification_label_unit
test  //packages/tddy-session-lifecycle:test-session_notification_presenter_unit
test  //packages/tddy-session-lifecycle:test-session_notifications_stream_acceptance
test  //packages/tddy-session-lifecycle:test-session_process_roots
test  //packages/tddy-session-lifecycle:test-session_start_deadline_acceptance
test  //packages/tddy-session-lifecycle:test-session_tool_env_acceptance
test  //packages/tddy-session-lifecycle:test-session_uploads_rpc
test  //packages/tddy-session-lifecycle:test-session_workflow_files_rpc
test  //packages/tddy-session-lifecycle:test-sessions_base_path_mismatch
test  //packages/tddy-session-lifecycle:test-signal_session
test  //packages/tddy-session-lifecycle:test-split_session_roster_routing_acceptance
test  //packages/tddy-session-lifecycle:test-ssh_exec_start_acceptance
test  //packages/tddy-session-lifecycle:test-stack_node_link_failure_tolerance_acceptance
test  //packages/tddy-session-lifecycle:test-staging_rpc_acceptance
test  //packages/tddy-session-lifecycle:test-start_cancel_acceptance
test  //packages/tddy-session-lifecycle:test-start_phase_acceptance
test  //packages/tddy-session-lifecycle:test-start_task_log_acceptance
test  //packages/tddy-session-lifecycle:test-stream_agent_activity_delta_rpc_acceptance
test  //packages/tddy-session-lifecycle:test-supervisor_spawn_delegation
test  //packages/tddy-session-lifecycle:test-tab_roster_acceptance
test  //packages/tddy-session-lifecycle:test-task_service_acceptance
test  //packages/tddy-session-lifecycle:test-terminal_control_acceptance
test  //packages/tddy-session-lifecycle:test-terminal_input_ack_acceptance
test  //packages/tddy-session-lifecycle:test-terminal_input_while_holding_control
test  //packages/tddy-session-lifecycle:test-terminal_mode_replay_acceptance
test  //packages/tddy-session-lifecycle:test-terminal_session_acceptance
test  //packages/tddy-session-lifecycle:test-terminal_session_usage_acceptance
test  //packages/tddy-session-lifecycle:test-tmux_new_session_acceptance
test  //packages/tddy-session-lifecycle:test-tmux_tabs_acceptance
test  //packages/tddy-session-lifecycle:test-tmux_wrapped_tab_acceptance
test  //packages/tddy-session-lifecycle:test-token_renewal_constants_agree
test  //packages/tddy-session-lifecycle:test-tool_session_git_identity
test  //packages/tddy-session-lifecycle:test-tool_session_host_socket
test  //packages/tddy-session-lifecycle:test-tool_session_liveness_acceptance
test  //packages/tddy-session-lifecycle:test-tool_session_local_gh
test  //packages/tddy-session-lifecycle:test-trunk_watch_vaults_acceptance
test  //packages/tddy-session-lifecycle:test-unified_worktree_base_acceptance
test  //packages/tddy-session-lifecycle:test-usage_context_acceptance
test  //packages/tddy-session-lifecycle:test-warp_cli_session
test  //packages/tddy-session-lifecycle:test-workspace_seed_admission_integration
test  //packages/tddy-session-lifecycle:test-workspace_session_acceptance
test  //packages/tddy-session-lifecycle:test-workspace_session_deletion_acceptance
test  //packages/tddy-session-lifecycle:test-workspace_session_placement_acceptance
test  //packages/tddy-session-lifecycle:test-workspace_session_start_acceptance
test  //packages/tddy-session-lifecycle:test-yaml_only_agent_acceptance
excluded packages/tddy-session-lifecycle/tests/claude_cli_tmux_session_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/close_session.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/delete_session.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/primary_checkout_claim_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/resume_tab_roster_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/sandbox_behavior_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/sandboxed_session_lifecycle_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/session_room_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/session_sync_livekit_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/shutdown_terminations.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/target_agent_tab_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
excluded packages/tddy-session-lifecycle/tests/target_shell_tab_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md
test  //packages/tddy-tool-engine:test-tool_engine_acceptance
test  //packages/tddy-worktree-service:test-branch_owner_unit
test  //packages/tddy-worktree-service:test-remote_git_relay_acceptance
```

### Initially screened excluded tests

- `packages/tddy-session-lifecycle/tests/claude_cli_tmux_session_acceptance.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/close_session.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/delete_session.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/primary_checkout_claim_acceptance.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/resume_tab_roster_acceptance.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/sandbox_behavior_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/sandboxed_session_lifecycle_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/session_room_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/session_sync_livekit_acceptance.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/shutdown_terminations.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/target_agent_tab_acceptance.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/target_git_key_session_acceptance.rs` — host-tool:ssh-keygen (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)
- `packages/tddy-session-lifecycle/tests/target_shell_tab_acceptance.rs` — uses-tmux-support (`docs/dev/todo/2026-12-22-bazel-tests-tddy-session-lifecycle.md`)

### Links revised in pass 2

- **No link changed** for `n5 (#1343)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator Step 6e decisions (2026-12-25, Q1 & Q4):**
  - **Q1 ACCEPTED:** Rule 10 size treatment **`none`** for `tddy-session-lifecycle` (18,982 prod / 54,253 test); full splits follow later from `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`.
  - **Q4 APPROVED:** Cut `tddy-session-lifecycle` → `tddy-test-hosts` via **closure injection** (a `ToolHost` factory parameter in `test_util::coding_agents_with_binaries_over`, `tddy-test-hosts` as `[dev-dependencies]`, no `test-util` Cargo feature).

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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-session-lifecycle-initial-discovery.md`)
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
