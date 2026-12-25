# Changeset: Bazel for the Rust crates, streak 3 — build tddy-telegram-control with Bazel

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — 1 crate (12 ws deps, 7 ws dev-deps, 26 integration tests + unit), relative include_str! fix if needed
**Snapshot mode:** full
**PR**: [#1346](https://github.com/uppin/tddy-coder/pull/1346) · **Branch**: `feature/bazel-rust-3/telegram-control` · **Title**: `build(bazel): build tddy-telegram-control with Bazel (#bazel-rust-3 8/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-telegram-control-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Updates progress on step 3 (`tddy-telegram-control` moved); `n10` claims final deletion.
- **Code issues:** `packages/tddy-telegram-control/docs/code-issues/` has 11 unclaimed code-shape findings (6 complexity, 1 CRAP, 4 oversized-file) — unrelated to adding Bazel files.

## Flat-dependency classification & edges

Re-planned 2026-12-25 against the updated flat-dependency policy in `#1357` (`cfc7ccc56c`, [`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md), planning rules 1, 2, 5, 8, 10 and 11).

| Package / target | Class (`crates.json`) | Role in this PR |
|---|---|---|
| `tddy-telegram-control` (`packages/tddy-telegram-control`) | `deep_module` | Moves onto Bazel; gains `//packages/tddy-telegram-control/api` (`has_api = True`) |
| `//packages/tddy-telegram-control/api` | `interface` (by name) | New `:api` subpackage: control-plane hook/event contracts (pure traits & value types) |
| `tddy-telegram` (`packages/tddy-telegram`) | `deep_module` | Gains `//packages/tddy-telegram/api` (`has_api = True`) |
| `//packages/tddy-telegram/api` | `interface` (by name) | New `:api` subpackage: `TelegramSender`, `InlineKeyboardRows`, `TELEGRAM_INTEGRATION_ID`, and pure elicitation/message value types (NO stateful coordinators, NO `TeloxideSender`, NO `TelegramGithubMappingStore` — rule 8 forbids putting behaviour/state/I/O into an interface) |

- **Hidden forbidden edge prevented (`tddy-telegram-control` → `tddy-tools-cli` via `test_bins`):**
  - `tests/telegram_start_agent_from_spec.rs` only symlinked `tddy-tools` into `AStubBin` alongside stub scripts (`claude`, `agent`, `acme`) for PATH discovery — it never executes `tddy-tools`. Replacing that symlink with a 2-line stub executable script (`#!/bin/sh\nexit 0`) removes any `test_bins` edge from `tddy-telegram-control` (`deep_module`) to `//packages/tddy-tools-cli` (`wiring`), which `guard_test` forbids.
- **Why `P360` (`tddy-telegram-control` → `tddy-telegram`) stays in `allowlist.json` here:**
  - `tddy-telegram-control` calls `tddy-telegram`'s stateful coordinators (`ActiveElicitationCoordinator`, `TelegramTrackedSessionCoordinator`, `TelegramGithubMappingStore` which does disk I/O) and `TeloxideSender`. Putting stateful coordinators or I/O into `//packages/tddy-telegram/api` would violate § *Interfaces* and Planning Rule 8. Therefore `//packages/tddy-telegram/api` holds strictly pure traits/types/constants, and `P360` stays active (with `waits_for: "#1346"` cleared) until a follow-up wiring refactor injects those coordinators from `tddy-daemon` (**Operator Step 6e 2026-12-25: KEEP `P360` APPROVED**).
- **Edges added (rule 11):**
  - `//packages/tddy-telegram-control:tddy-telegram-control` → `//packages/tddy-telegram-control/api` (own interface)
  - `//packages/tddy-telegram:tddy-telegram` → `//packages/tddy-telegram/api` (own interface)
  - `//packages/tddy-telegram/api:api` and `//packages/tddy-telegram-control/api:api` → libraries & contracts only
- **Root `BUILD.bazel` `FLAT_DEPENDENCY_PACKAGES`:** move `tddy-telegram-control` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-telegram-control/api"` and `"tddy-telegram/api"`.
- **Allowlist rows (`waits_for: "#1346"`):** 0 rows cut (no behaviour stuffed into `:api`), 0 rows added; clear `"waits_for": "#1346"` on all 12 rows (`P352`–`P360`, `T40`–`T42`).
- **Confirmations (rule 1):** This PR adds **no edge from a deep module to the implementation of another** (beyond the 12 pre-existing allowlisted rows moving onto Bazel) and adds **no allowlist row**.
- **Size (rule 10 — `tools/flat-dependencies/lines.py` on `origin/master` `23d90ad3d`):**

  | Target | Production lines before | Production lines after | Test lines before / after | Treatment |
  |---|---|---|---|---|
  | `tddy-telegram-control` | 5,987 | ~5,880 (+ `:api` ~110) | 7,561 / 7,561 | none |
  | `tddy-telegram` | 1,005 | ~920 (+ `:api` ~85) | 571 / 571 | none |

- **Alignment note — `#1357` stateful-library reclassification (2026-12-25; do not re-plan yet — align after `#1357`'s new head lands):**
  - `#1357` (`66ac53d02`) appended **2 new rows** with `waits_for: "#1346"` (both real refs; keep and clear `waits_for` at green): **`P556`** (`tddy-telegram-control` → `tddy-fs`) and **`T66`** (`tddy-telegram-control` → `tddy-actions`). Neither `//packages/tddy-telegram/api` nor `//packages/tddy-telegram-control/api` depends on any reclassified crate.

## Affected packages

- [`tddy-telegram-control`](../../../packages/tddy-telegram-control/)
- Bazel layer: `bazel/acceptance/telegram-control.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-telegram-control.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-telegram-control.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Move `tddy-telegram-control` (12 workspace deps, 7 dev-deps, 26 integration tests + unit tests) onto Bazel, converting any `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), ...))` in its tests to relative paths (Lesson 32).

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `packages/tddy-telegram-control/BUILD.bazel`: `tddy_rust_crate` with all 12 workspace deps, 7 dev-deps, `test_bins = {"tddy-tools": "//packages/tddy-tools-cli"}`, `test_data` / `test_compile_data` as needed, unit + all 26 integration tests
- Convert `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), ...))` in `session_chaining_phase2_acceptance.rs` and `telegram_chain_workflow_dispatch_acceptance.rs` to relative `include_str!` paths if needed (Lesson 32, cargo-neutral)
- Root `BUILD.bazel`: move `tddy-telegram-control` from `_OFF_BAZEL` to `_ON_BAZEL`
- `bazel/acceptance/telegram-control.txt`

- **Flat-dependency alignment (`#1357` @ `cfc7ccc56c`):**
  - Create `packages/tddy-telegram/api/` and `packages/tddy-telegram-control/api/` (`tddy_rust_api`, `mod _api_dispatch`, `has_api = True`, pure traits/types/constants only — no stateful coordinators or I/O in `:api`)
  - Replace PATH-only `tddy_tools_binary()` symlink in `packages/tddy-telegram-control/tests/telegram_start_agent_from_spec.rs` with a stub executable script (`#!/bin/sh\nexit 0`), avoiding a forbidden `deep_module` → `wiring` `test_bins` edge to `//packages/tddy-tools-cli`
  - Root `BUILD.bazel`: move `tddy-telegram-control` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-telegram/api"` and `"tddy-telegram-control/api"` to `FLAT_DEPENDENCY_PACKAGES`
  - Clear `waits_for: "#1346"` on `P352`–`P360` and `T40`–`T42` in `tools/flat-dependencies/allowlist.json`
  - Verify `scripts/flat-dependencies-check.sh` exits 0

## Boundaries

- Does not touch `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, or `tddy-desktop` (`n5 (#1343)`, `n7 (#1345)`, `n9`, `n10` own them)
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`

## Placement

**Streak:** `#bazel-rust-3` — n8 of 10
**Unit:** stack `libwebrtc-livekit` — position 8 of 10 (n1 · n2 · n3 · n4 · n5 · n6 · n7 · **n8** · n9 · n10)
**Base:** `feature/bazel-rust-3/daemon-rpc` (`n7 (#1345)`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** depends on `n5 (#1343)` (`tddy-session-lifecycle`) and `n3 (#1341)` (`tddy-tools-cli`); above `n7 (#1345)` due to linear stack flattening inside Wave 4 (both have 2 transitive dependents)

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n3 (#1341)` livekit-clis (`feature/bazel-rust-3/livekit-clis`) | `//packages/tddy-tools-cli` + `test_bins` | `telegram_start_agent_from_spec.rs` invokes `tddy-tools` | modify `n3 (#1341)`'s Bazel targets |
| `n5 (#1343)` session-lifecycle (`feature/bazel-rust-3/session-lifecycle`) | `//packages/tddy-session-lifecycle` | `tddy-telegram-control` normal dep | modify `packages/tddy-session-lifecycle/BUILD.bazel` |
| `#1357` flat-dependencies-policy (standalone off `master`) | `tddy_rust_api`, `has_api`, `guard_test`, `lines_test`, `FLAT_DEPENDENCY_PACKAGES` | Creates `//packages/tddy-telegram/api` and `//packages/tddy-telegram-control/api`; clears `waits_for: "#1346"` on 12 rows | put `tddy-tools-cli` in `test_bins`, put stateful coordinators into `:api`, or add any allowlist row |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/telegram-control.txt`, the acceptance list below
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 4 of 6
**Greenable independently:** once `n3 (#1341)` and `n5 (#1343)` are green: `tddy-telegram-control` depends on `tddy-session-lifecycle` (normal) and `tddy-tools` binary (`n7 (#1345)` sits below only because `gh stack` is linear)
**Concurrent with:** `n7 (#1345)` (`daemon-rpc`)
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
- Wave 4: `n7 (#1345)` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3 (#1341)` above `n2 (#1340)`, `n4 (#1342)` above `n3 (#1341)`, `n6 (#1344)` above `n5 (#1343)`, and `n8` above `n7 (#1345)` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-telegram-control` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/telegram-control.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `feature/bazel-rust-3/daemon-rpc`, `tddy-telegram-control` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-telegram-control` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-telegram-control`](../../../packages/tddy-telegram-control/) | `True` | — | — | `tddy-coding-agent-specs`, `tddy-core`, `tddy-daemon-extensions`, `tddy-daemon-kernel`, `tddy-fs`, `tddy-host-service`, `tddy-rpc`, `tddy-service`, `tddy-session-activity`, `tddy-session-lifecycle`, `tddy-spawn`, `tddy-telegram` | `tddy-actions`, `tddy-agent-launch`, `tddy-fs`, `tddy-github`, `tddy-projects`, `tddy-testing-commons`, `tddy-workspace-bins` | 26 incl / 0 excl |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-3/daemon-rpc` (`/pr-stack-rebase`) and confirm predecessor acceptance passes. Confirm `bazel/acceptance/telegram-control.txt` fails with missing `//packages/tddy-telegram-control`.
2. [ ] Write `packages/tddy-telegram-control/BUILD.bazel` (all 12 workspace `deps`, 7 `dev_deps`, `test_bins = {"tddy-tools": "//packages/tddy-tools-cli"}`, `test_data` / `test_compile_data` for any sibling reads). Fix any `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), ...))` in `session_chaining_phase2_acceptance.rs` and `telegram_chain_workflow_dispatch_acceptance.rs` to relative paths (Lesson 32, verified under `./test -p tddy-telegram-control`).
3. [ ] Move `tddy-telegram-control` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; confirm `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
4. [ ] Run all 26 integration tests + `-unit` (Lesson 34: screen every test, exclude only proven non-owned causes with a crate TODO).
5. [ ] Diff `bazel query 'kind(rust_test, //packages/tddy-telegram-control:all)'` against the list (Lessons 27, 28). Run `fs_port` negative control on `tddy-telegram-control` (Lesson 13).
6. [ ] Stress with `--nocache_test_results --runs_per_test=20`; run `scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt`, then `scripts/bazel-acceptance.sh --all`.
7. [ ] Update cause TODO rows, record lessons in `.agents/skills/migration-to-bazel/SKILL.md`, run `./test -p tddy-telegram-control` if Rust changed, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

### Flat-dependency green steps (re-plan 2026-12-25, after `#1357` lands on `master`)

1. [ ] Create `packages/tddy-telegram/api/{BUILD.bazel,lib.rs,mod.rs}` (`TelegramSender`, `InlineKeyboardRows`, `TELEGRAM_INTEGRATION_ID`, pure message/elicitation types — no stateful coordinators or I/O) and wire `mod _api_dispatch` + `has_api = True`.
2. [ ] Create `packages/tddy-telegram-control/api/{BUILD.bazel,lib.rs,mod.rs}` (control-plane hook/event contracts) and wire `mod _api_dispatch` + `has_api = True`.
3. [ ] Replace `symlink(tddy_tools_binary(), stubs.binary("tddy-tools"))` in `packages/tddy-telegram-control/tests/telegram_start_agent_from_spec.rs` with a stub executable script (`#!/bin/sh\nexit 0`) so `packages/tddy-telegram-control/BUILD.bazel` needs no `test_bins` edge to `//packages/tddy-tools-cli` (`wiring`).
4. [ ] Update root `BUILD.bazel`: move `tddy-telegram-control` from `_OFF_BAZEL` to `_ON_BAZEL` and add `"tddy-telegram/api"` and `"tddy-telegram-control/api"` to `FLAT_DEPENDENCY_PACKAGES`.
5. [ ] Strip `"waits_for": "#1346"` from `P352`–`P360` and `T40`–`T42` in `tools/flat-dependencies/allowlist.json` (all 12 rows now match live Bazel edges; **`waits_for` reaches 0 across the entire workspace!**).
6. [ ] Verify `scripts/flat-dependencies-check.sh` exits 0 and `scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt` exits 0; record final Metrics before/after in the PR body.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):** `bazel/acceptance/telegram-control.txt` (`1 build`, `27 test`, `0 excluded`): list syntax and `excluded` TODO validation pass (`problems=0` across 0 new crate TODO file(s)); every target crate (`packages/tddy-telegram-control`) has no `BUILD.bazel` yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/telegram-control.txt`:

```
# build(bazel): build tddy-telegram-control with Bazel (#bazel-rust-3 8/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/telegram-control.txt
build //packages/tddy-telegram-control:tddy-telegram-control
test  //packages/tddy-telegram-control:tddy-telegram-control-unit
test  //packages/tddy-telegram-control:test-agent_notification_telegram_acceptance
test  //packages/tddy-telegram-control:test-agent_notification_telegram_unit
test  //packages/tddy-telegram-control:test-fs_port
test  //packages/tddy-telegram-control:test-question_alert_acceptance
test  //packages/tddy-telegram-control:test-question_alert_render
test  //packages/tddy-telegram-control:test-session_chaining_phase2_acceptance
test  //packages/tddy-telegram-control:test-session_chaining_phase2_unit
test  //packages/tddy-telegram-control:test-session_notifications_acceptance
test  //packages/tddy-telegram-control:test-telegram_agent_choices_unit
test  //packages/tddy-telegram-control:test-telegram_branch_conflict_acceptance
test  //packages/tddy-telegram-control:test-telegram_chain_workflow_dispatch_acceptance
test  //packages/tddy-telegram-control:test-telegram_claude_cli_activity_alert_acceptance
test  //packages/tddy-telegram-control:test-telegram_concurrent_elicitation_integration
test  //packages/tddy-telegram-control:test-telegram_deleted_project_picker
test  //packages/tddy-telegram-control:test-telegram_github_link
test  //packages/tddy-telegram-control:test-telegram_multi_select_acceptance
test  //packages/tddy-telegram-control:test-telegram_notification_subscriber_unit
test  //packages/tddy-telegram-control:test-telegram_notifier
test  //packages/tddy-telegram-control:test-telegram_operator_channel_acceptance
test  //packages/tddy-telegram-control:test-telegram_reads_no_agent_config
test  //packages/tddy-telegram-control:test-telegram_session_control_integration
test  //packages/tddy-telegram-control:test-telegram_start_agent_from_spec
test  //packages/tddy-telegram-control:test-telegram_start_claude_acceptance
test  //packages/tddy-telegram-control:test-telegram_start_cursor_acceptance
test  //packages/tddy-telegram-control:test-telegram_tracked_session_acceptance
test  //packages/tddy-telegram-control:test-telegram_workflow_launch_acceptance
```

### Initially screened excluded tests

None planned up front (Lesson 34: `/green` screens every test first and excludes only proven non-owned causes).

### Links revised in pass 2

- **No link changed** for `n8 (#1346)`: acceptance list and excluded-test screen confirm the exact crate and ancestor dependencies planned in Pass 1.

## Decisions & trade-offs

- **Operator Step 6e decision (2026-12-25, Q3):** **KEEP `P360`** (`tddy-telegram-control` → `tddy-telegram`) — only pure traits and constants go in `//packages/tddy-telegram/api`; a later daemon-wiring PR cuts `P360`.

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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-telegram-control-initial-discovery.md`)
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
