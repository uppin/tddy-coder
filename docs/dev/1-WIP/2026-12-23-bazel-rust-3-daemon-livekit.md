# Changeset: Bazel for the Rust crates, streak 3 — build tddy-daemon-livekit and tddy-room-testkit

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — 2 crates (17 integration + unit tests) plus re-enabling tddy-daemon-auth (unit + 2 integration) and tddy-agent-launch/session_git_identity
**Snapshot mode:** full
**PR**: [#1340](https://github.com/uppin/tddy-coder/pull/1340) · **Branch**: `feature/bazel-rust-3/daemon-livekit` · **Title**: `build(bazel): build tddy-daemon-livekit and tddy-room-testkit (#bazel-rust-3 2/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-daemon-livekit-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-daemon-auth.md`](../todo/2026-12-22-bazel-tests-tddy-daemon-auth.md) — **✅ RESOLVED HERE**: Adding `//packages/tddy-daemon-livekit` and `//packages/tddy-livekit` to `tddy-daemon-auth`'s `dev_deps`, dropping `unit_tests = False` and both `excluded_tests` closes the entire TODO; `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-tests-tddy-agent-launch.md`](../todo/2026-12-22-bazel-tests-tddy-agent-launch.md) — **⚠ DURING**: Re-enables `tests/session_git_identity.rs` using `//packages/tddy-daemon-livekit:tddy-daemon-livekit-cargo-files` in `test_data`; narrows the TODO (tmux and sshd/multi-bin tests remain).
- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Drops `tddy-daemon-livekit` and `tddy-room-testkit` rows; `n10` claims final deletion.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Updates progress on step 3; `n10` claims final deletion.
- **Code issues:** `packages/tddy-daemon-livekit/docs/code-issues/` has 2 unclaimed code-shape findings (`complexity-patch-parse-take-c-quoted.md`, `heavy-params-metadata-publish-connect-common-room-publish-metadata.md`) — unrelated to adding Bazel files. `tddy-room-testkit` has no `docs/code-issues/` (unanalyzed).

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 6, 7, 10 and 11). This PR rebases onto `master` after `#1357` lands and never modifies `#1357`.

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-daemon-livekit` (`packages/tddy-daemon-livekit`) | `deep_module` | Moves onto Bazel; gains `//packages/tddy-daemon-livekit/api`; cuts `P111`, `P113`, `T7` |
| `//packages/tddy-daemon-livekit/api` | `interface` (by name) | New `:api` subpackage: `SessionTokenMinter`, `WorktreeSource`, `RemoteSnapshotSource`, `SessionTerminalBridge`, `AdvertisedSigningKey`, `LIVEKIT_INTEGRATION_ID`, `RosterError`, `RoomRoster` (no LiveKit SDK deps) |
| `tddy-room-testkit` (`packages/tddy-room-testkit`) | `wiring_tests_only` | Moves onto Bazel with **`testonly = True`** on every target |
| `tddy-credential-sync` / `//packages/tddy-credential-sync/api` | `deep_module` / `interface` | Consumed via `//packages/tddy-credential-sync/api` (shipped in `#1357`) |
| `tddy-daemon-auth` (`packages/tddy-daemon-auth`) | `deep_module` | Re-enables unit + 2 integration tests; `dev_deps` on `//packages/tddy-daemon-livekit` matches existing row `T5` |
| `tddy-worktree-service` (`packages/tddy-worktree-service`) | `deep_module` | Adds `dev_deps` on `//packages/tddy-daemon-livekit` so existing row `T53` matches a live Bazel edge |
| `tddy-agent-launch` (`packages/tddy-agent-launch`) | `deep_module` | Re-enables `test-session_git_identity` via `test_data` (`tddy-daemon-livekit-cargo-files`, texts/files only) |

- **Edges added (rule 11):**
  - `//packages/tddy-daemon-livekit:tddy-daemon-livekit` → `//packages/tddy-daemon-livekit/api` (own interface)
  - `//packages/tddy-daemon-livekit:tddy-daemon-livekit` → `//packages/tddy-credential-sync/api` (interface; replaces `tddy-credential-sync` implementation)
  - `//packages/tddy-daemon-livekit/api:api` → `//packages/tddy-daemon-extensions`, `//packages/tddy-workflow`, `//packages/tddy-rpc` (libraries and contracts only — `//packages/tddy-fs` dropped because `#1357` reclassified `tddy-fs` to `deep_module`)
  - `//packages/tddy-room-testkit:*` (`wiring_tests_only`, `testonly = True`) → its existing dependencies
  - `//packages/tddy-daemon-auth:*` (tests) → `//packages/tddy-daemon-livekit:tddy-daemon-livekit` (pre-existing row `T5`, `waits_for` cleared)
  - `//packages/tddy-worktree-service:*` (tests) → `//packages/tddy-daemon-livekit:tddy-daemon-livekit` (pre-existing row `T53`, `waits_for` cleared)
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-daemon-livekit` and `tddy-room-testkit` from `_OFF_BAZEL` to `_ON_BAZEL` and append `"tddy-daemon-livekit/api"` to `FLAT_DEPENDENCY_PACKAGES`.
- **Allowlist rows cut (3 rows + 3 `MAY_STAY` lines deleted in `tools/flat-dependencies/guard_test.py`):**
  - `P111` (`tddy-daemon-livekit` → `tddy-accounts`) — dead dependency (0 refs in `src/` and `tests/`); delete from `packages/tddy-daemon-livekit/Cargo.toml` and omit from `BUILD.bazel`.
  - `P113` (`tddy-daemon-livekit` → `tddy-credential-sync`) — `src/livekit_peer_transport.rs` uses only `{Ack, PeerId, PeerTransport, SignedAdvertisement, TransportError, WrappedRecords}`, all exported by `//packages/tddy-credential-sync/api` (`#1357`).
  - `T7` (`tddy-daemon-livekit` → `tddy-credentials`) — dead dev-dependency (0 refs in `src/` and `tests/`); delete from `packages/tddy-daemon-livekit/Cargo.toml` and omit from `BUILD.bazel`.
- **Remaining `waits_for: "#1340"` rows cleared (10 rows stay active without `waits_for`):** `P112`, `P114`–`P120`, `T5`, `T53`.
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** (beyond the pre-existing allowlisted rows `P112`, `P114`–`P120`, `T5`, `T53` that move onto Bazel unchanged) and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before | Production lines after | Test lines before / after | Treatment |
  |---|---|---|---|---|
  | `tddy-daemon-livekit` | 5,518 | ~5,400 (+ `:api` ~120) | 4,565 / 4,565 | none |
  | `tddy-room-testkit` | 689 | 689 | 173 / 173 | none |
  | `tddy-daemon-auth` | 1,500 | 1,500 | 4,915 / 4,915 | none |
  | `tddy-worktree-service` | 5,827 | 5,827 | 7,194 / 7,194 | none |
  | `tddy-agent-launch` | **34,709** (over limit) | **34,709** (unchanged) | **20,356** / 20,356 | **none** (Bazel `BUILD.bazel` edit only; 0 Rust lines added; split order tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) |

- **Alignment note — `#1357` stateful-library reclassification (2026-12-25; do not re-plan yet — align after `#1357`'s new head lands):**
  - `#1357` (`66ac53d02`) appended **2 new `P` rows** with `waits_for: "#1340"` (both real live deps, keep and clear `waits_for` at green): **`P458`** (`tddy-daemon-livekit` → `tddy-fs`) and **`P459`** (`tddy-daemon-livekit` → `tddy-metrics`). Existing `P111`/`P113`/`T7` cuts are unchanged. *(Also note: `#1358` moves `session_room_exec_tool_acceptance.rs` into `packages/tddy-room-testkit/tests/` with `tddy-daemon-rpc` as a Cargo dev-dep; `#1340` keeps that test excluded on a TODO until `#1345` brings `tddy-daemon-rpc` onto Bazel.)*
  - **`:api` fix applied above:** dropped `//packages/tddy-fs` from `//packages/tddy-daemon-livekit/api` so the interface depends only on libraries and contracts (`tddy-daemon-extensions`, `tddy-workflow`, `tddy-rpc`). `tddy-room-testkit` (`wiring_tests_only`) is unaffected.

## Affected packages

- [`tddy-daemon-livekit`](../../../packages/tddy-daemon-livekit/)
- [`tddy-room-testkit`](../../../packages/tddy-room-testkit/)
- Bazel layer: `bazel/acceptance/daemon-livekit.txt`, root `BUILD.bazel`, `packages/tddy-daemon-auth/BUILD.bazel`, `packages/tddy-agent-launch/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon-livekit.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon-livekit.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-daemon-livekit` (16 integration tests + unit tests) and `tddy-room-testkit` (1 integration test) onto Bazel, and re-enable the already-on-Bazel tests waiting on `tddy-daemon-livekit`: `tddy-daemon-auth` (2 integration tests + unit tests, closing its TODO) and `tddy-agent-launch/tests/session_git_identity.rs`.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-daemon-livekit/BUILD.bazel`: `tddy_rust_crate` with `test_data = ["//:workspace-cargo-files", "@rules_rust//rust/toolchain:current_cargo_files"]` and `test_run_env` for `CARGO` (for `dependency_boundary_unit.rs`), all 16 integration tests + unit tests
- `packages/tddy-room-testkit/BUILD.bazel`: `tddy_rust_crate` with `hub_room.rs` + `-unit`
- Root `BUILD.bazel`: move `tddy-daemon-livekit` and `tddy-room-testkit` from `_OFF_BAZEL` to `_ON_BAZEL`
- Re-enable `tddy-daemon-auth` (`cross_crate_session_token_acceptance.rs`, `token_service_acceptance.rs`, and `-unit`) and `tddy-agent-launch`'s `session_git_identity.rs` (`test_data` for `tddy-daemon-livekit-cargo-files`), removing old `excluded` lines from `bazel/acceptance/daemon-kernel.txt` and `bazel/acceptance/agent-launch.txt`
- `bazel/acceptance/daemon-livekit.txt`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - `packages/tddy-daemon-livekit/api/` (`BUILD.bazel` via `tddy_rust_api`, `lib.rs`, `mod.rs`) re-exported through `mod _api_dispatch` in `packages/tddy-daemon-livekit/src/lib.rs` (`has_api = True`)
  - `packages/tddy-room-testkit/BUILD.bazel`: set `testonly = True` on every target (`wiring_tests_only`)
  - Remove dead deps `tddy-accounts` (`P111`) and `tddy-credentials` (`T7`) from `packages/tddy-daemon-livekit/Cargo.toml`; switch `src/livekit_peer_transport.rs` and `BUILD.bazel` to `//packages/tddy-credential-sync/api` (`P113`)
  - Wire `//packages/tddy-daemon-livekit` into `packages/tddy-worktree-service/BUILD.bazel` `dev_deps` so `T53` matches a live Bazel edge
  - Root `BUILD.bazel`: add `"tddy-daemon-livekit/api"` to `FLAT_DEPENDENCY_PACKAGES`
  - `tools/flat-dependencies/allowlist.json` & `tools/flat-dependencies/guard_test.py` (`MAY_STAY`): delete `P111`, `P113`, `T7`; clear `waits_for: "#1340"` on `P112`, `P114`–`P120`, `T5`, `T53`
  - Verify `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0

## Boundaries

- Does not change `MODULE.bazel` or `tddy-livekit` (`n1 (#1339)` owns them)
- Does not move `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, or any CLI crate (`n3`, `n5`, `n7`, `n9` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n2 of 10
**Unit:** stack `libwebrtc-livekit` — position 2 of 10 (n1 · **n2** · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/libwebrtc-livekit` (`n1 (#1339)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `//packages/tddy-livekit` (`n1 (#1339)`); leads Wave 2 alongside `n3` with 6 transitive dependents

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit`, pinned `libwebrtc` annotation, macOS `-ObjC` | `tddy-daemon-livekit` links `//packages/tddy-livekit` | modify `MODULE.bazel` libwebrtc annotations or `tddy-livekit/BUILD.bazel` |
| `#1357` flat-dependencies-policy (`feature/bazel-rust-3/flat-dependencies-policy`, standalone off `master`) | `tddy_rust_api`, `tddy_rust_crate(has_api, testonly)`, `//packages/tddy-credential-sync/api`, `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Consumes `//packages/tddy-credential-sync/api`, creates `//packages/tddy-daemon-livekit/api`, sets `testonly = True` on `tddy-room-testkit`, deletes `P111`/`P113`/`T7` + `MAY_STAY` | modify `#1357` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/daemon-livekit.txt`, the acceptance list below
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 2 of 6
**Greenable independently:** once `n1 (#1339)` (`libwebrtc-livekit`) is green: `bazel build` of `tddy-daemon-livekit` requires `//packages/tddy-livekit`
**Concurrent with:** `n3` (`livekit-clis`), `n4` (`screenshare-bridges`)
**Blocks:** `n5` (`session-lifecycle`), `n6` (`livekit-e2e-compat`), `n7` (`daemon-rpc`), `n9` (`daemon`), and `n8`/`n10` transitively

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
- Wave 2: `n2` (6), `n3` (6), `n4` (0)
- Wave 3: `n5` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3` above `n2`, `n4` above `n3`, `n6` above `n5`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-daemon-livekit`, `tddy-room-testkit` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/daemon-livekit.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/libwebrtc-livekit`, `tddy-daemon-livekit`, `tddy-room-testkit` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-daemon-livekit`, `tddy-room-testkit` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-daemon-livekit`](../../../packages/tddy-daemon-livekit/) | `True` | — | — | `tddy-accounts`, `tddy-core`, `tddy-credential-sync`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-fs`, `tddy-host-service`, `tddy-limits`, `tddy-livekit`, `tddy-metrics`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-workflow`, `tddy-worktree-service` | `tddy-credentials`, `tddy-fs`, `tddy-testing-commons`, `tddy-workspace-bins` | 16 incl / 0 excl |
| [`tddy-room-testkit`](../../../packages/tddy-room-testkit/) | `True` | — | — | `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-host-service`, `tddy-rpc`, `tddy-service` | `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-host-service`, `tddy-rpc`, `tddy-service` | 1 incl / 0 excl |

#### Re-enabled tests in already-on-Bazel crates (Lesson 38)

| Crate | Target re-enabled | Previously excluded in | TODO |
|---|---|---|---|
| `tddy-daemon-auth` | `test  //packages/tddy-daemon-auth:tddy-daemon-auth-unit` | bazel/acceptance/daemon-kernel.txt (unit_tests = False removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `tddy-daemon-auth` | `test  //packages/tddy-daemon-auth:test-cross_crate_session_token_acceptance` | bazel/acceptance/daemon-kernel.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `tddy-daemon-auth` | `test  //packages/tddy-daemon-auth:test-token_service_acceptance` | bazel/acceptance/daemon-kernel.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-auth.md` |
| `tddy-agent-launch` | `test  //packages/tddy-agent-launch:test-session_git_identity` | bazel/acceptance/agent-launch.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-launch.md` |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/libwebrtc-livekit` (`/pr-stack-rebase`) and confirm `scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt` passes. Confirm `bazel/acceptance/daemon-livekit.txt` fails with missing packages.
2. [ ] Write `packages/tddy-daemon-livekit/BUILD.bazel` (include `test_data = ["//:workspace-cargo-files", "@rules_rust//rust/toolchain:current_cargo_files"]` and `test_run_env = {"CARGO": "../$(rlocationpath @rules_rust//rust/toolchain:current_cargo_files)"}` for `dependency_boundary_unit.rs`) and `packages/tddy-room-testkit/BUILD.bazel`.
3. [ ] Move `tddy-daemon-livekit` and `tddy-room-testkit` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Re-enable `tddy-daemon-auth` (`dev_deps += ["//packages/tddy-daemon-livekit", "//packages/tddy-livekit"]`, drop `unit_tests = False` and `excluded_tests`, remove old `excluded` lines from `bazel/acceptance/daemon-kernel.txt`) and `tddy-agent-launch`'s `session_git_identity.rs` (`test_data += ["//packages/tddy-daemon-livekit:tddy-daemon-livekit-cargo-files"]`, remove from `excluded_tests` and `bazel/acceptance/agent-launch.txt`, narrow its TODO).
5. [ ] Run all targets in `bazel/acceptance/daemon-livekit.txt` (Lesson 34: screen first, only exclude a test with a proven non-owned cause); diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list (Lessons 27, 28).
6. [ ] Negative control on `tddy-daemon-livekit:test-fs_port` (Lesson 13): plant `std::fs::read("x")` in `src/lib.rs`, confirm failure names the line, restore.
7. [ ] Stress with `--nocache_test_results --runs_per_test=20` on any test spawning processes or writing temp files (Lessons 44, 53); then run `scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt` and `scripts/bazel-acceptance.sh --all`.
8. [ ] Update cause TODO rows (`2026-12-22-bazel-livekit-webrtc.md`, `2026-12-22-bazel-rust-3-native-sdks.md`), record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run scoped cargo check if any Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] Rebase onto `master` after `#1357` merges so `tddy_rust_api`, `has_api`, `testonly`, `//packages/tddy-credential-sync/api`, `FLAT_DEPENDENCY_PACKAGES`, and `scripts/flat-dependencies-check.sh` are present.
2. [ ] Remove dead deps `tddy-accounts` (`[dependencies]`) and `tddy-credentials` (`[dev-dependencies]`) from `packages/tddy-daemon-livekit/Cargo.toml` (0 refs in `src/` and `tests/`).
3. [ ] Create `packages/tddy-daemon-livekit/api/{BUILD.bazel,lib.rs,mod.rs}` exporting `SessionTokenMinter`, `WorktreeSource`, `RemoteSnapshotSource`, `SessionTerminalBridge`, `AdvertisedSigningKey`, `LIVEKIT_INTEGRATION_ID`, `RosterError`, `RoomRoster` with zero LiveKit SDK deps; wire `mod _api_dispatch` in `packages/tddy-daemon-livekit/src/lib.rs` and `has_api = True` in `packages/tddy-daemon-livekit/BUILD.bazel`.
4. [ ] Switch `packages/tddy-daemon-livekit/src/livekit_peer_transport.rs` and `packages/tddy-daemon-livekit/BUILD.bazel` `deps` to `//packages/tddy-credential-sync/api` (cutting `P113`).
5. [ ] Set `testonly = True` on `tddy_rust_crate` in `packages/tddy-room-testkit/BUILD.bazel`.
6. [ ] Add `//packages/tddy-daemon-livekit` to `packages/tddy-worktree-service/BUILD.bazel` `dev_deps` so `T53` matches a live Bazel edge (alongside `T5` on `tddy-daemon-auth`).
7. [ ] Update root `BUILD.bazel`: move `tddy-daemon-livekit` and `tddy-room-testkit` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-daemon-livekit/api"` to `FLAT_DEPENDENCY_PACKAGES`.
8. [ ] Update `tools/flat-dependencies/allowlist.json` and `MAY_STAY` in `tools/flat-dependencies/guard_test.py`: delete `P111`, `P113`, `T7` (never reusing row numbers) and strip `"waits_for": "#1340"` from `P112`, `P114`–`P120`, `T5`, `T53`.
9. [ ] Verify `scripts/flat-dependencies-check.sh` exits 0 (`//tools/flat-dependencies:guard_test` and `:lines_test`) and `scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt` exits 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/daemon-livekit.txt` (`2 build`, `23 test`, `0 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 0 new crate TODO file(s)); every target crate (`packages/tddy-daemon-livekit`, `packages/tddy-room-testkit`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/daemon-livekit.txt`:

```
# build(bazel): build tddy-daemon-livekit and tddy-room-testkit (#bazel-rust-3 2/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/daemon-livekit.txt
build //packages/tddy-daemon-livekit:tddy-daemon-livekit
test  //packages/tddy-daemon-livekit:tddy-daemon-livekit-unit
test  //packages/tddy-daemon-livekit:test-daemon_advertisement_attachment_cap
test  //packages/tddy-daemon-livekit:test-dependency_boundary_unit
test  //packages/tddy-daemon-livekit:test-fs_port
test  //packages/tddy-daemon-livekit:test-plugin_holds_only_livekit_work
test  //packages/tddy-daemon-livekit:test-room_outbox_acceptance
test  //packages/tddy-daemon-livekit:test-room_tokens
test  //packages/tddy-daemon-livekit:test-session_activity_attribution_acceptance
test  //packages/tddy-daemon-livekit:test-session_activity_delta_acceptance
test  //packages/tddy-daemon-livekit:test-session_activity_frame_acceptance
test  //packages/tddy-daemon-livekit:test-session_activity_wiring_acceptance
test  //packages/tddy-daemon-livekit:test-session_room_not_a_repository_acceptance
test  //packages/tddy-daemon-livekit:test-session_room_wiring_acceptance
test  //packages/tddy-daemon-livekit:test-session_rooms_port
test  //packages/tddy-daemon-livekit:test-split_rooms
test  //packages/tddy-daemon-livekit:test-stream_livekit_rooms_rpc
test  //packages/tddy-daemon-livekit:test-worktree_activity
build //packages/tddy-room-testkit:tddy-room-testkit
test  //packages/tddy-room-testkit:tddy-room-testkit-unit
test  //packages/tddy-room-testkit:test-hub_room
test  //packages/tddy-daemon-auth:tddy-daemon-auth-unit
test  //packages/tddy-daemon-auth:test-cross_crate_session_token_acceptance
test  //packages/tddy-daemon-auth:test-token_service_acceptance
test  //packages/tddy-agent-launch:test-session_git_identity
```

### Initially screened excluded tests

None planned up front (Lesson 34: `/green` screens every test first and excludes only proven non-owned causes).

### Links revised in pass 2

- **No link changed** for `n2 (#1340)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4` and `n6` inside Waves 2 and 3.
  2. **External `MODULE.bazel` dependencies approved (`n1 (#1339)`):** `http_archive` for the 4 pinned `webrtc-a545de4` prebuilt `libwebrtc` zips (`github.com/livekit/rust-sdks`) + BCR `platforms` and `rules_cc` (zero new Cargo crates).
  3. **Platform scope & planner host:** pin all 4 host `libwebrtc` archives; macOS is the primary acceptance host; document Linux host prerequisites (`clang++ >= 21`, `pkg-config` for `glib-2.0`/`pipewire`/`webkit2gtk-4.1`). On the 13G-free Linux planner host (`mantas-udoo-ros`), Pass 2 verifies `excluded` TODO checks and Cargo/Bun tests locally while leaving `bazel` execution to the macOS `/green` host.
  4. **Docker/LiveKit-container tests (~36 files across 5 crates):** excluded with per-crate TODOs; all non-Docker tests run under Bazel.
  5. **Tauri Desktop (`n10`) & multi-package `test_bins` (`n3`):** `tddy-desktop` builds and tests in dev mode on Bazel (cargo-neutral `build.rs` staging; `tauri build` packaging stays on cargo); `bazel/rust.bzl` gains a Starlark symlink staging directory for multi-package `TDDY_WORKSPACE_BIN_DIR` in `n3`.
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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-daemon-livekit-initial-discovery.md`)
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
