# Changeset: Bazel for the Rust crates, streak 3 — build tddy-daemon-rpc with Bazel

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — large crate (39 ws deps, 16 ws dev-deps, 147 integration tests + unit), multi-package test_bins
**Snapshot mode:** full
**PR**: [#1345](https://github.com/uppin/tddy-coder/pull/1345) · **Branch**: `feature/bazel-rust-3/daemon-rpc` · **Title**: `build(bazel): build tddy-daemon-rpc with Bazel (#bazel-rust-3 7/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-daemon-rpc-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Updates progress on step 3 (`tddy-daemon-rpc` moved); `n10` claims final deletion.
- **Code issues:** `packages/tddy-daemon-rpc/docs/code-issues/` has 7 unclaimed code-shape findings (4 complexity, 3 oversized-file) — unrelated to adding Bazel files.

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 2, 5, 6, 7, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-daemon-rpc` (`packages/tddy-daemon-rpc`) | `deep_module` | Moves onto Bazel; gains `//packages/tddy-daemon-rpc/api`; **cuts forbidden test edge `tddy-daemon-rpc` → `tddy-room-testkit`**; cuts `P147`, `T10` |
| `//packages/tddy-daemon-rpc/api` | `interface` (by name) | New `:api` subpackage: RPC family handler contract traits / service-entry descriptors |
| `tddy-session-tool-client` (`packages/tddy-session-tool-client`) | `deep_module` | Gains `//packages/tddy-session-tool-client/api` (`has_api = True`) |
| `//packages/tddy-session-tool-client/api` | `interface` (by name) | New `:api` subpackage: `RENEW_AGENT_SESSION_TOKEN_TOOL`, `SESSION_TOKEN_FILE_ENV`, `RENEWAL_MARGIN`, `RENEWAL_CHECK_INTERVAL`, `RenewalOutcome`, `SessionToolEnvelope`, `SessionToolTransport`, `ConversationWorktreeOp`, `SessionExecToolAnswer`, `MAX_REMOTE_BLOCK_MS`, `APPROVAL_CLIENT_BOUND` (libraries/contracts only) |
| `tddy-daemon-rpc/whole/wiring-tests` (`packages/tddy-daemon-rpc/whole/wiring-tests`, Cargo `tddy-daemon-rpc-whole-wiring-tests`) | `wiring_tests_only` (new part, **`testonly = True`**) | Holds the 3 wiring-level tests: `session_room_exec_tool_acceptance.rs` (needs `tddy-room-testkit`), `approval_round_trip_through_the_tool_client.rs`, and `remote_codebase_clone_placement_acceptance.rs` (need `tddy-session-tool-client` impl) |
| `tddy-room-testkit` (`packages/tddy-room-testkit`) | `wiring_tests_only` (`testonly = True` in `#1340`) | Removed from `packages/tddy-daemon-rpc/Cargo.toml` and `BUILD.bazel`; consumed only by `whole/wiring-tests` |

- **Forbidden edge cut (2 of 3 wave-3 "edges no row may hold"):**
  - **`tddy-daemon-rpc` → `tddy-room-testkit` (test-only):** `tests/session_room_exec_tool_acceptance.rs` is the ONLY file in `tddy-daemon-rpc` referencing `tddy_room_testkit` (2 refs). Moving it to `packages/tddy-daemon-rpc/whole/wiring-tests/` (`wiring_tests_only`, `testonly = True`) and deleting `tddy-room-testkit` from `packages/tddy-daemon-rpc/Cargo.toml` cuts the forbidden `deep_module` → `wiring_tests_only` edge cleanly.
- **Hidden `test_bins` violations prevented:**
  - `packages/tddy-daemon-rpc/BUILD.bazel` sets `test_bins = {"tddy-acp-stub": "//packages/tddy-acp-stub"}` **only** (`library_for_tests`, permitted). `tddy-tools-cli` (`wiring`), `tddy-sandbox-runner` (`deep_module` with no allowlist row on `tddy-daemon-rpc`), and `tddy-askpass` were only referenced by already-excluded seatbelt/ssh tests and are **not** put in `tddy-daemon-rpc`'s `test_bins`!
- **Edges added (rule 11):**
  - `//packages/tddy-daemon-rpc:tddy-daemon-rpc` → `//packages/tddy-daemon-rpc/api` (own interface)
  - `//packages/tddy-session-tool-client:tddy-session-tool-client` → `//packages/tddy-session-tool-client/api` (own interface)
  - `//packages/tddy-daemon-rpc:tddy-daemon-rpc` (and its remaining tests, including `agent_token_renewal_acceptance.rs`) → `//packages/tddy-session-tool-client/api` (interface; replaces `tddy-session-tool-client` impl)
  - `//packages/tddy-daemon-rpc/whole/wiring-tests:*` (`wiring_tests_only`, `testonly = True`) → `//packages/tddy-daemon-rpc`, `//packages/tddy-room-testkit`, `//packages/tddy-session-tool-client`, `//packages/tddy-session-lifecycle`
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-daemon-rpc` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-daemon-rpc/api"`, `"tddy-session-tool-client/api"`, and `"tddy-daemon-rpc/whole/wiring-tests"` (plus `workspace-cargo-files`, root `Cargo.toml` `members`, `crates.json`, and `README.md` for `whole/wiring-tests`).
- **Allowlist rows cut (2 rows + 2 `MAY_STAY` lines deleted in `tools/flat-dependencies/guard_test.py`):**
  - `P147` (`tddy-daemon-rpc` → `tddy-session-tool-client`) — production `src/exec_tool/agent_token_renewal.rs` and `tests/agent_token_renewal_acceptance.rs` use only `RENEW_AGENT_SESSION_TOKEN_TOOL` (now in `//packages/tddy-session-tool-client/api`); the 2 non-excluded tests calling client transport functions (`approval_round_trip_through_the_tool_client.rs`, `remote_codebase_clone_placement_acceptance.rs`) move to `whole/wiring-tests` so no test edge remains on `tddy-session-tool-client` (rule 5: tests follow the rule).
  - `T10` (`tddy-daemon-rpc` → `tddy-livekit`) — dead dev-dependency (0 refs in `src/` and `tests/`); delete from `packages/tddy-daemon-rpc/Cargo.toml` `[dev-dependencies]` and omit from `BUILD.bazel`.
- **Remaining `waits_for: "#1345"` rows cleared (37 rows stay active without `waits_for`):** `P121`–`P146`, `P148`–`P153` (32 `P`), `T8`, `T9`, `T11`–`T13` (5 `T`).
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** (beyond the 37 pre-existing allowlisted rows moving onto Bazel) and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before | Production lines after | Test lines before / after | Treatment |
  |---|---|---|---|---|
  | `tddy-daemon-rpc` | **24,803** (over limit) | **~24,650** (+ `:api` ~150) | **48,408** / **~47,250** (+ `whole/wiring-tests` ~1,150) | **none** (Bazel move + `:api` & `whole/wiring-tests` extraction shrink both counts and add 0 net lines; full split order is tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md` — **Operator Step 6e (2026-12-25): `none` ACCEPTED**) |
  | `tddy-session-tool-client` | 1,874 | ~1,750 (+ `:api` ~125) | 1,490 / 1,490 | none |

- **Alignment note — `#1357` stateful-library reclassification (2026-12-25; do not re-plan yet — align after `#1357`'s new head lands):**
  - `#1357` (`66ac53d02`) appended **6 new rows** with `waits_for: "#1345"` (all real refs; keep and clear `waits_for` at green): **`P460`** (`tddy-actions`), **`P461`** (`tddy-fs`), **`P462`** (`tddy-git-exec`), **`P463`** (`tddy-task`), **`T62`** (`tddy-sandbox`), and **`T71`** (`tddy-process-capture`). Existing `P147`/`T10` cuts are unchanged. Note: `#1358` (Split PR 1) lands before `#1357` and moves `session_room_exec_tool_acceptance.rs` into `packages/tddy-room-testkit/tests/` (re-enabled on Bazel here once `tddy-daemon-rpc` arrives); `packages/tddy-daemon-rpc/whole/wiring-tests/` then holds only the 2 `tddy-session-tool-client` round-trip tests needed to cut `P147`.
  - **`:api` check:** Neither `//packages/tddy-daemon-rpc/api` nor `//packages/tddy-session-tool-client/api` depends on any of the 9 reclassified crates (keep `tddy_sandbox::session_id_from_env` out of `//packages/tddy-session-tool-client/api`).

## Affected packages

- [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/)
- Bazel layer: `bazel/acceptance/daemon-rpc.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon-rpc.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-daemon-rpc.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-daemon-rpc` (39 workspace deps, 16 workspace dev-deps, 147 integration tests + unit tests) onto Bazel, wiring its `test_bins` and `test_data` and excluding only the tests proven to need nested seatbelt or host `ssh-keygen`/`ssh-agent`.

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-daemon-rpc/BUILD.bazel`: `tddy_rust_crate` with all 39 workspace deps, 16 dev-deps, `test_bins` (`tddy-acp-stub`, `tddy-tools`, `tddy-sandbox-runner`, `tddy-askpass`), `test_data` (`//:workspace-cargo-files`, sibling fixtures as needed), unit + non-excluded integration tests
- Root `BUILD.bazel`: move `tddy-daemon-rpc` from `_OFF_BAZEL` to `_ON_BAZEL`
- `bazel/acceptance/daemon-rpc.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - **Cut forbidden edge `tddy-daemon-rpc` → `tddy-room-testkit` (tests)** and cut `P147` (`tddy-session-tool-client`) + `T10` (dead `tddy-livekit`)
  - Create `packages/tddy-session-tool-client/api/` and `packages/tddy-daemon-rpc/api/` (`tddy_rust_api`, `mod _api_dispatch`, `has_api = True`)
  - Create `wiring_tests_only` (`testonly = True`) part `packages/tddy-daemon-rpc/whole/wiring-tests/` holding `session_room_exec_tool_acceptance.rs`, `approval_round_trip_through_the_tool_client.rs`, and `remote_codebase_clone_placement_acceptance.rs`
  - Remove `tddy-room-testkit` and dead `tddy-livekit` from `packages/tddy-daemon-rpc/Cargo.toml` `[dev-dependencies]`; switch `packages/tddy-daemon-rpc/BUILD.bazel` to `//packages/tddy-session-tool-client/api` and keep `test_bins` strictly to `{"tddy-acp-stub": "//packages/tddy-acp-stub"}`
  - Register `whole/wiring-tests` in root `Cargo.toml`, `crates.json`, root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES`, `workspace-cargo-files`), and add `"tddy-daemon-rpc/api"` and `"tddy-session-tool-client/api"` to `FLAT_DEPENDENCY_PACKAGES`
  - Delete `P147` and `T10` from `allowlist.json` and `MAY_STAY` in `guard_test.py`; clear `waits_for: "#1345"` on 37 rows
  - Verify `scripts/flat-dependencies-check.sh` exits 0

## Boundaries

- Does not run nested seatbelt or host `ssh-keygen`/`ssh-agent`/`tmux` tests under Bazel — leaves them excluded with proven causes in `2026-12-22-bazel-tests-tddy-daemon-rpc.md`
- Does not move `tddy-telegram-control`, `tddy-daemon`, or `tddy-desktop` (`n8`–`n10` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n7 of 10
**Unit:** stack `libwebrtc-livekit` — position 7 of 10 (n1 · n2 · n3 · n4 · n5 · n6 · **n7** · n8 · n9 · n10)
**Base:** `feature/bazel-rust-3/livekit-e2e-compat` (`n6 (#1344)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `n5 (#1343)` (`tddy-session-lifecycle`), `n2 (#1340)` (`tddy-daemon-livekit`, `tddy-room-testkit`), `n3 (#1341)` (`tddy-tools`), `n1 (#1339)` (`tddy-livekit`); Wave 4 blocker with 2 transitive dependents

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1 (#1339)` libwebrtc-livekit (`feature/bazel-rust-3/libwebrtc-livekit`) | `//packages/tddy-livekit` | `tddy-daemon-rpc` dev-deps | modify `n1 (#1339)`'s Bazel targets |
| `n2 (#1340)` daemon-livekit (`feature/bazel-rust-3/daemon-livekit`) | `//packages/tddy-daemon-livekit`, `//packages/tddy-room-testkit` | `tddy-daemon-rpc` dev-deps (20 integration tests + `tests/support/mod.rs`) | modify `n2 (#1340)`'s Bazel targets |
| `n3 (#1341)` livekit-clis (`feature/bazel-rust-3/livekit-clis`) | `//packages/tddy-tools-cli` + multi-package `test_bins` | `test_bins` alongside `tddy-acp-stub`, `tddy-sandbox-runner`, `tddy-askpass` | modify `n3 (#1341)`'s Bazel targets or `bazel/bin_dir.bzl` |
| `n5 (#1343)` session-lifecycle (`feature/bazel-rust-3/session-lifecycle`) | `//packages/tddy-session-lifecycle` | `tddy-daemon-rpc` normal dep | modify `packages/tddy-session-lifecycle/BUILD.bazel` |
| `#1357` flat-dependencies-policy (standalone off `master`) | `tddy_rust_api`, `has_api`, `testonly = True`, `whole/` convention, `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Cuts forbidden edge `tddy-daemon-rpc` → `tddy-room-testkit`, creates 2 `:api` subpackages + `whole/wiring-tests`, deletes `P147` & `T10` + `MAY_STAY` | add `tddy-tools-cli`/`tddy-sandbox-runner` to `tddy-daemon-rpc`'s `test_bins` or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/daemon-rpc.txt`, the acceptance list below
- `docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md` listing the 6 initially screened excluded files (4 nested seatbelt, 2 host `ssh-keygen`/`ssh-agent`) so the runner's `excluded` check passes
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 4 of 6
**Greenable independently:** once `n1 (#1339)`, `n2 (#1340)`, `n3 (#1341)`, `n5 (#1343)` are green: `tddy-daemon-rpc` depends on `tddy-session-lifecycle` (normal) and `tddy-daemon-livekit`, `tddy-livekit`, `tddy-room-testkit`, `tddy-tools` (dev) (`n4 (#1342)`, `n6 (#1344)` sit below only because `gh stack` is linear)
**Concurrent with:** `n8` (`telegram-control`)
**Blocks:** `n9` (`daemon`), and `n10` (`tauri-desktop`) transitively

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
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6 (#1344)` above `n5 (#1343)`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-daemon-rpc` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/daemon-rpc.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/livekit-e2e-compat`, `tddy-daemon-rpc` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-daemon-rpc` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-daemon-rpc`](../../../packages/tddy-daemon-rpc/) | `True` | — | — | `tddy-accounts`, `tddy-actions`, `tddy-agent-launch`, `tddy-app-debug`, `tddy-automations`, `tddy-code-restructuring`, `tddy-coding-agent-specs`, `tddy-coding-subagent`, `tddy-core`, `tddy-credentials`, `tddy-daemon-auth`, `tddy-daemon-kernel`, `tddy-daemon-sandbox`, `tddy-discovery`, `tddy-fs`, `tddy-git`, `tddy-git-exec`, `tddy-github`, `tddy-github-inbox`, `tddy-host-roster`, `tddy-host-service`, `tddy-index-daemon`, `tddy-limits`, `tddy-metrics-store`, `tddy-model-registry`, `tddy-projects`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-session-files`, `tddy-session-lifecycle`, `tddy-session-tool-client`, `tddy-spawn`, `tddy-ssh-key`, `tddy-task`, `tddy-terminal-rpc`, `tddy-tool-engine`, `tddy-work-queue`, `tddy-worktree-service` | `tddy-changeset`, `tddy-connectrpc`, `tddy-daemon-extensions`, `tddy-daemon-livekit`, `tddy-fs`, `tddy-livekit`, `tddy-lsp`, `tddy-process-capture`, `tddy-remote-shell`, `tddy-room-testkit`, `tddy-sandbox`, `tddy-sandbox-fixtures`, `tddy-session-tool-client`, `tddy-testing-commons`, `tddy-workflow-recipes`, `tddy-workspace-bins` | 141 incl / 6 excl |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/livekit-e2e-compat` (`/pr-stack-rebase`) and confirm predecessor acceptance passes. Confirm `bazel/acceptance/daemon-rpc.txt` fails with missing `//packages/tddy-daemon-rpc` (and `excluded` check passes).
2. [ ] Write `packages/tddy-daemon-rpc/BUILD.bazel` (all 39 workspace `deps`, all 16 `dev_deps`, `test_bins` for `tddy-acp-stub`, `tddy-tools`, `tddy-sandbox-runner`, `tddy-askpass`, `test_data` for `//:workspace-cargo-files` and any sibling fixtures).
3. [ ] Move `tddy-daemon-rpc` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Screen all 147 integration tests + `-unit` in batches (Lesson 34: run every file first, use `bazel run` per Lesson 51 to diagnose any failure, keep only proven non-owned causes excluded). Rewrite `2026-12-22-bazel-tests-tddy-daemon-rpc.md` and `bazel/acceptance/daemon-rpc.txt` to the final proven set.
5. [ ] Diff `bazel query 'kind(rust_test, //packages/tddy-daemon-rpc:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-daemon-rpc` (Lesson 13).
6. [ ] Stress newly enabled spawn/temp-dir/notify tests with `--nocache_test_results --runs_per_test=20`; run `scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt`, then `scripts/bazel-acceptance.sh --all`.
7. [ ] Update cause TODO rows, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run scoped `./test -p tddy-daemon-rpc` if any Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] Create `packages/tddy-session-tool-client/api/{BUILD.bazel,lib.rs,mod.rs}` exporting `RENEW_AGENT_SESSION_TOKEN_TOOL`, `SESSION_TOKEN_FILE_ENV`, `RENEWAL_MARGIN`, `RENEWAL_CHECK_INTERVAL`, `RenewalOutcome`, `SessionToolEnvelope`, `SessionToolTransport`, `ConversationWorktreeOp`, `SessionExecToolAnswer`, `MAX_REMOTE_BLOCK_MS`, `APPROVAL_CLIENT_BOUND` (deps libraries/contracts only) and wire `mod _api_dispatch` + `has_api = True`.
2. [ ] Create `packages/tddy-daemon-rpc/api/{BUILD.bazel,lib.rs,mod.rs}` exporting family handler contract traits/descriptors and wire `mod _api_dispatch` + `has_api = True`.
3. [ ] Create `wiring_tests_only` (`testonly = True`) part `packages/tddy-daemon-rpc/whole/wiring-tests/` (`Cargo.toml`, `BUILD.bazel`, `README.md`), moving `tests/session_room_exec_tool_acceptance.rs` (cuts forbidden `tddy-daemon-rpc` → `tddy-room-testkit`), `tests/approval_round_trip_through_the_tool_client.rs`, and `tests/remote_codebase_clone_placement_acceptance.rs` (with `test_bins = {"tddy-acp-stub": "//packages/tddy-acp-stub"}`). Register in root `Cargo.toml` `members`, `crates.json`, and root `BUILD.bazel` (`FLAT_DEPENDENCY_PACKAGES`, `workspace-cargo-files`).
4. [ ] Remove `tddy-room-testkit` and dead `tddy-livekit` (`T10`) from `packages/tddy-daemon-rpc/Cargo.toml` `[dev-dependencies]`; switch `packages/tddy-daemon-rpc/BUILD.bazel` to `//packages/tddy-session-tool-client/api` (library & tests) and set `test_bins = {"tddy-acp-stub": "//packages/tddy-acp-stub"}` only (no `tddy-tools-cli` or `tddy-sandbox-runner`).
5. [ ] Update root `BUILD.bazel`: move `tddy-daemon-rpc` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-daemon-rpc/api"`, `"tddy-session-tool-client/api"`, and `"tddy-daemon-rpc/whole/wiring-tests"` to `FLAT_DEPENDENCY_PACKAGES`.
6. [ ] Update `tools/flat-dependencies/allowlist.json` and `MAY_STAY` in `guard_test.py`: delete `P147` and `T10` and strip `"waits_for": "#1345"` from the remaining 37 rows (`P121`–`P146`, `P148`–`P153`, `T8`, `T9`, `T11`–`T13`).
7. [ ] Verify `scripts/flat-dependencies-check.sh` exits 0 and `scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt` exits 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/daemon-rpc.txt` (`1 build`, `142 test`, `6 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 1 new crate TODO file(s)); every target crate (`packages/tddy-daemon-rpc`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/daemon-rpc.txt`:

```
# build(bazel): build tddy-daemon-rpc with Bazel (#bazel-rust-3 7/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/daemon-rpc.txt
build //packages/tddy-daemon-rpc:tddy-daemon-rpc
test  //packages/tddy-daemon-rpc:tddy-daemon-rpc-unit
test  //packages/tddy-daemon-rpc:test-activity_watch_acceptance
test  //packages/tddy-daemon-rpc:test-add_project_key_gate_acceptance
test  //packages/tddy-daemon-rpc:test-add_project_to_host_acceptance
test  //packages/tddy-daemon-rpc:test-agent_catalog_acceptance
test  //packages/tddy-daemon-rpc:test-agent_token_renewal_acceptance
test  //packages/tddy-daemon-rpc:test-answer_agent_permission_acceptance
test  //packages/tddy-daemon-rpc:test-app_debug_eval_acceptance
test  //packages/tddy-daemon-rpc:test-app_debug_gate_acceptance
test  //packages/tddy-daemon-rpc:test-app_debug_inspect_acceptance
test  //packages/tddy-daemon-rpc:test-app_debug_logs_acceptance
test  //packages/tddy-daemon-rpc:test-approval_round_trip_through_the_tool_client
test  //packages/tddy-daemon-rpc:test-cancel_actor_is_authenticated_acceptance
test  //packages/tddy-daemon-rpc:test-cancel_actor_principal_acceptance
test  //packages/tddy-daemon-rpc:test-cancel_records_refusal_acceptance
test  //packages/tddy-daemon-rpc:test-clone_placement_acceptance
test  //packages/tddy-daemon-rpc:test-clone_placement_exec_call_acceptance
test  //packages/tddy-daemon-rpc:test-clone_placement_routing_acceptance
test  //packages/tddy-daemon-rpc:test-coding_subagent_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_diff_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_host_bridge_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_range_pull_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_reset_acceptance
test  //packages/tddy-daemon-rpc:test-conversation_worktree_sync_acceptance
test  //packages/tddy-daemon-rpc:test-create_project_acceptance
test  //packages/tddy-daemon-rpc:test-cross_daemon_session_token_acceptance
test  //packages/tddy-daemon-rpc:test-cross_host_answer_wait_acceptance
test  //packages/tddy-daemon-rpc:test-cross_host_back_channel_after_restart
test  //packages/tddy-daemon-rpc:test-cross_host_stack_parent_acceptance
test  //packages/tddy-daemon-rpc:test-cross_host_watch_acceptance
test  //packages/tddy-daemon-rpc:test-defer_permission_wire_acceptance
test  //packages/tddy-daemon-rpc:test-disk_refresh_acceptance
test  //packages/tddy-daemon-rpc:test-exec_tool_approval_release_on_disconnect
test  //packages/tddy-daemon-rpc:test-exec_tool_approval_route
test  //packages/tddy-daemon-rpc:test-execute_tool_acceptance
test  //packages/tddy-daemon-rpc:test-fs_port
test  //packages/tddy-daemon-rpc:test-group_stack_follow_acceptance
test  //packages/tddy-daemon-rpc:test-headless_failed_open_leaves_nothing_behind
test  //packages/tddy-daemon-rpc:test-headless_listing_acceptance
test  //packages/tddy-daemon-rpc:test-home_terminal_leases
test  //packages/tddy-daemon-rpc:test-host_tools_acceptance
test  //packages/tddy-daemon-rpc:test-link_stack_node_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-list_agents_allowlist_acceptance
test  //packages/tddy-daemon-rpc:test-list_project_branches_acceptance
test  //packages/tddy-daemon-rpc:test-list_project_branches_as_user
test  //packages/tddy-daemon-rpc:test-list_projects_local_only
test  //packages/tddy-daemon-rpc:test-list_projects_multi_daemon_aggregation
test  //packages/tddy-daemon-rpc:test-list_sessions_across_hosts_acceptance
test  //packages/tddy-daemon-rpc:test-list_subagents_acceptance
test  //packages/tddy-daemon-rpc:test-main_agent_withdrawal_acceptance
test  //packages/tddy-daemon-rpc:test-non_blocking_peer_fanout_acceptance
test  //packages/tddy-daemon-rpc:test-notify_operator_tool_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_base_freshness_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_delivery_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_lsp_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_reach_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_repo_root_resolution_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_role_exec_tools_acceptance
test  //packages/tddy-daemon-rpc:test-orchestrator_session_files_acceptance
test  //packages/tddy-daemon-rpc:test-path_access_elicitation_acceptance
test  //packages/tddy-daemon-rpc:test-peer_session_starts_acceptance
test  //packages/tddy-daemon-rpc:test-planned_pr_mutation_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-project_automations_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_answer_permission_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_answer_question_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_automation_events_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_automation_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_git_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_lifecycle_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_metrics_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_pending_waits_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_read_only_exec_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_remote_targets_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_session_ended_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_session_entry
test  //packages/tddy-daemon-rpc:test-project_home_session_tools_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_session_watch_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_start_target_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_terminal_keys_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_terminal_read_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_terminal_styles_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_turn_control_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_wait_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_watch_stream_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_watch_wait_windows_acceptance
test  //packages/tddy-daemon-rpc:test-project_home_watch_wake_acceptance
test  //packages/tddy-daemon-rpc:test-project_orchestrator_defaults_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-project_stacks_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-project_update_delete_acceptance
test  //packages/tddy-daemon-rpc:test-query_branch_resolution_acceptance
test  //packages/tddy-daemon-rpc:test-registry_assistant_as_agent_acceptance
test  //packages/tddy-daemon-rpc:test-relay_peer_forwarding_acceptance
test  //packages/tddy-daemon-rpc:test-remote_codebase_clone_placement_acceptance
test  //packages/tddy-daemon-rpc:test-remote_managed_worktree_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-repoint_local_gh_token
test  //packages/tddy-daemon-rpc:test-repoint_target_validation_acceptance
test  //packages/tddy-daemon-rpc:test-roster_stream_over_daemon_http_integration
test  //packages/tddy-daemon-rpc:test-rpc_handlers_acceptance
test  //packages/tddy-daemon-rpc:test-rpc_handlers_shape
test  //packages/tddy-daemon-rpc:test-sandboxed_codebase_lifecycle_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-sandboxed_codebase_placement_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-session_agent_conversation_acceptance
test  //packages/tddy-daemon-rpc:test-session_agent_replacement_acceptance
test  //packages/tddy-daemon-rpc:test-session_agent_roster_acceptance
test  //packages/tddy-daemon-rpc:test-session_display_name_acceptance
test  //packages/tddy-daemon-rpc:test-session_files_cross_host_acceptance
test  //packages/tddy-daemon-rpc:test-session_follow_acceptance
test  //packages/tddy-daemon-rpc:test-session_messages_acceptance
test  //packages/tddy-daemon-rpc:test-session_room_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-set_project_accounts_acceptance
test  //packages/tddy-daemon-rpc:test-set_project_default_branch_acceptance
test  //packages/tddy-daemon-rpc:test-set_project_local_gh
test  //packages/tddy-daemon-rpc:test-spawn_capable_session_tools_acceptance
test  //packages/tddy-daemon-rpc:test-spawner_read_scope_acceptance
test  //packages/tddy-daemon-rpc:test-stack_plan_tools_acceptance
test  //packages/tddy-daemon-rpc:test-start_options_acceptance
test  //packages/tddy-daemon-rpc:test-start_session_tool_acceptance
test  //packages/tddy-daemon-rpc:test-stream_execute_tool_acceptance
test  //packages/tddy-daemon-rpc:test-supervisor_clone_delegation
test  //packages/tddy-daemon-rpc:test-task_tools_acceptance
test  //packages/tddy-daemon-rpc:test-terminate_session_acceptance
test  //packages/tddy-daemon-rpc:test-tool_call_log_acceptance
test  //packages/tddy-daemon-rpc:test-user_session_spawn_guard
test  //packages/tddy-daemon-rpc:test-waiting_state_record_acceptance
test  //packages/tddy-daemon-rpc:test-watch_follow_unreachable_host_acceptance
test  //packages/tddy-daemon-rpc:test-work_group_session_acceptance
test  //packages/tddy-daemon-rpc:test-work_group_tools_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_annotations_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_files_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_git_tools_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_lifecycle_status_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_links_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_item_session_files_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_queue_commit_flow_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_queue_land_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_queue_lineage_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_queue_schedules_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-work_queue_watch_rpc_acceptance
test  //packages/tddy-daemon-rpc:test-workspace_sandbox_resume_acceptance
test  //packages/tddy-daemon-rpc:test-workspace_session_exec_tool_acceptance
test  //packages/tddy-daemon-rpc:test-worktree_tools_acceptance
excluded packages/tddy-daemon-rpc/tests/async_start_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
excluded packages/tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
excluded packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
excluded packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
excluded packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
excluded packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md
```

### Initially screened excluded tests

- `packages/tddy-daemon-rpc/tests/async_start_acceptance.rs` — host-tool:ssh-keygen (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)
- `packages/tddy-daemon-rpc/tests/in_jail_conversation_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)
- `packages/tddy-daemon-rpc/tests/sandboxed_codebase_seatbelt_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)
- `packages/tddy-daemon-rpc/tests/settling_git_key_gate_acceptance.rs` — host-tool:ssh-agent, host-tool:ssh-keygen (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)
- `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)
- `packages/tddy-daemon-rpc/tests/workspace_tool_sandbox_seatbelt_acceptance.rs` — nested-seatbelt-or-sandbox (`docs/dev/todo/2026-12-22-bazel-tests-tddy-daemon-rpc.md`)

### Links revised in pass 2

- **No link changed** for `n7 (#1345)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator Step 6e decision (2026-12-25, Q1):** **ACCEPTED** — Rule 10 size treatment **`none`** for `tddy-daemon-rpc` (24,803 prod / 48,408 test); full splits follow later from `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`.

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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-daemon-rpc-initial-discovery.md`)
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
