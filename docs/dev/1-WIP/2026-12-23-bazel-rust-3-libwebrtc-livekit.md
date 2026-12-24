# Changeset: Bazel for the Rust crates, streak 3 — pin prebuilt libwebrtc and build tddy-livekit and tddy-livekit-testkit

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — new MODULE.bazel http_archive + crate.annotation for webrtc-sys (4 host triples), macOS -ObjC select(), 2 crates + 3 unblocked crates
**Snapshot mode:** full
**PR**: [#1339](https://github.com/uppin/tddy-coder/pull/1339) · **Branch**: `feature/bazel-rust-3/libwebrtc-livekit` · **Title**: `build(bazel): pin prebuilt libwebrtc and build tddy-livekit and tddy-livekit-testkit (#bazel-rust-3 1/10)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-23-bazel-rust-3-libwebrtc-livekit-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-tests-tddy-screen-sharing.md`](../todo/2026-12-22-bazel-tests-tddy-screen-sharing.md) — **✅ RESOLVED HERE**: Adding `//packages/tddy-livekit` to `tddy-screen-sharing`'s `dev_deps` and removing `unit_tests = False` re-enables its last excluded target; `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-tests-tddy-session-files.md`](../todo/2026-12-22-bazel-tests-tddy-session-files.md) — **✅ RESOLVED HERE**: Adding `//packages/tddy-livekit` to `tddy-session-files`'s `dev_deps` and removing `tests/context_file_frames_unit.rs` from `excluded_tests` closes its last exclusion; `/wrap-context-docs` deletes this file.
- [`2026-12-22-bazel-tests-tddy-worktree-service.md`](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md) — **⚠ DURING**: Re-enables `tddy-worktree-service` unit tests (`dev_deps` + drop `unit_tests = False`); narrows the TODO (integration tests waiting on `tddy-session-lifecycle` come back in `n5`, `upload-pack` in `#bazel-rust-2`, tmux/docker stay).
- [`2026-12-22-bazel-livekit-webrtc.md`](../todo/2026-12-22-bazel-livekit-webrtc.md) — **⚠ DURING**: Resolves the `webrtc-sys` / `LK_CUSTOM_WEBRTC` / `-ObjC` root blocker and drops `tddy-livekit` and `tddy-livekit-testkit` rows; `n10` claims final deletion once the last row leaves.
- [`2026-12-22-bazel-rust-3-native-sdks.md`](../todo/2026-12-22-bazel-rust-3-native-sdks.md) — **⚠ DURING**: Completes step 1 of the native-SDK roadmap; `n10` claims final deletion.
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — **ℹ INFORMATIVE**: Informs `webrtc-sys` annotation approach; stays open.
- **Code issues:** `packages/tddy-livekit/docs/code-issues/complexity-participant-run.md` is unclaimed and unrelated (code-shape finding; this PR adds Bazel files and touches no Rust in `tddy-livekit`). `tddy-livekit-testkit` has no `docs/code-issues/` (unanalyzed).

## Affected packages

- [`tddy-livekit`](../../../packages/tddy-livekit/)
- [`tddy-livekit-testkit`](../../../packages/tddy-livekit-testkit/)
- Bazel layer: `bazel/acceptance/libwebrtc-livekit.txt`, root `BUILD.bazel`, `MODULE.bazel`, `bazel/libwebrtc.bzl`, `bazel/BUILD.bazel`, `bazel/rust.bzl`, `scripts/webrtc-prebuilt.test.ts`, `packages/tddy-screen-sharing/BUILD.bazel`, `packages/tddy-session-files/BUILD.bazel`, `packages/tddy-worktree-service/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-libwebrtc-livekit.md`](../../ft/build/1-WIP/PRD-2026-12-23-bazel-rust-3-libwebrtc-livekit.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

Add pinned prebuilt `libwebrtc` (`webrtc-a545de4`, exact match for `Cargo.lock`'s `webrtc-sys-build 0.3.21`) in `MODULE.bazel` via `http_archive` + `bazel/libwebrtc.bzl` + `crate.annotation` (`LK_CUSTOM_WEBRTC`) and macOS `-ObjC` `select()` linkopt, add a Bun drift guard in `scripts/webrtc-prebuilt.test.ts`, move `tddy-livekit` and `tddy-livekit-testkit` onto Bazel, and re-enable the already-on-Bazel tests blocked only by `tddy-livekit` (`tddy-screen-sharing` unit tests, `tddy-session-files` `context_file_frames_unit.rs`, and `tddy-worktree-service` unit tests).

Streak `#bazel-rust-3` finishes the Rust workspace migration started in `#bazel-rust` (#1292–#1304) and `#bazel-rust-2`
(#1306–#1338): it moves the remaining 20 crates — the LiveKit/webrtc graph (`webrtc-sys`'s prebuilt `libwebrtc`
pinned at `webrtc-a545de4`) and Tauri Desktop (`packages/tddy-desktop/src-tauri`) — onto the host-only Bazel build
beside cargo.

## Responsibility

- `MODULE.bazel` (own commit): `http_archive` for the 4 host prebuilt `libwebrtc` archives from `github.com/livekit/rust-sdks` release `webrtc-a545de4` (`mac-arm64`, `mac-x64`, `linux-x64`, `linux-arm64`) pinned by SHA256 digest, `bazel_dep` for `platforms` and `rules_cc` (operator-approved 2026-12-23), and `crate.annotation(crate = "webrtc-sys", ...)` exposing `LK_CUSTOM_WEBRTC` + `libwebrtc.a` (`cc_import`) + macOS `-ObjC`
- `bazel/libwebrtc.bzl` and `bazel/BUILD.bazel`: platform-selecting `//bazel:libwebrtc` rule exposing `WEBRTC_DIR` via `TemplateVariableInfo` (following `bazel/cmake.bzl` Lesson 55) and `//bazel:libwebrtc_lib` (`cc_import` selecting the host triple's `lib/libwebrtc.a`)
- `bazel/rust.bzl`: macOS `select()` support for `-C link-arg=-ObjC` (or `linkopts` / `rustc_flags` on binaries/tests linking `tddy-livekit`, matching `.cargo/config.toml`)
- `scripts/webrtc-prebuilt.test.ts`: guard test ensuring the `WEBRTC_TAG` pinned in `MODULE.bazel` / `bazel/libwebrtc.bzl` matches `Cargo.lock`'s `webrtc-sys-build` and `.github/actions/webrtc-prebuilt/action.yml`
- Root `BUILD.bazel`: export `.config/livekit-server.image` (`tddy-livekit-testkit`'s `include_str!`), and move `tddy-livekit` and `tddy-livekit-testkit` from `_OFF_BAZEL` to `_ON_BAZEL`
- `packages/tddy-livekit/BUILD.bazel` (`build_script = True`, all 4 integration tests + unit tests) and `packages/tddy-livekit-testkit/BUILD.bazel` (`unique_room`, `livekit_tests_use_unique_rooms` with `//:workspace-cargo-files`, `-unit`, excluding `livekit_testkit_integration.rs` for Docker)
- Re-enable `tddy-screen-sharing` unit tests (`packages/tddy-screen-sharing/BUILD.bazel`), `tddy-session-files` `context_file_frames_unit.rs` (`packages/tddy-session-files/BUILD.bazel`), and `tddy-worktree-service` unit tests (`packages/tddy-worktree-service/BUILD.bazel`), removing their old `excluded` lines
- `bazel/acceptance/libwebrtc-livekit.txt` and `docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md`

## Boundaries

- Does not move any downstream LiveKit crate (`tddy-daemon-livekit`, CLIs, screenshare bridges, `tddy-e2e`, daemon, Tauri) — those belong to `n2`–`n10`
- Does not run Docker/LiveKit-server container tests under Bazel (`livekit_testkit_integration.rs` stays excluded with its TODO per operator decision 2026-12-23)
- Does not add a Linux LLVM/clang-21 or Linux `pkg-config` sysroot toolchain in Bazel — pins the Linux `libwebrtc` archives and documents the Linux host prerequisites (`clang++ >= 21`, `glib-2.0`/`gobject-2.0`/`gio-2.0` headers) in `docs/dev/guides/bazel.md`
- No CI workflow change; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, or `.cargo/config.toml`

## Placement

**Streak:** `#bazel-rust-3` — n1 of 10
**Unit:** stack `libwebrtc-livekit` — position 1 of 10 (**n1** · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10)
**Base:** trunk (`master`)
**Snapshot mode:** full — Bazel and Rust paths (`scripts/ci-web-only.ts` classifies them `full`); the worktree builds Rust normally
**Why stacked:** root of `stack libwebrtc-livekit`; every remaining crate in `#bazel-rust-3` depends directly or transitively on `tddy-livekit` and/or `tddy-livekit-testkit`

## Dependencies

None — this is the root node of `stack libwebrtc-livekit`, based directly on `master`. All of its workspace dependencies are already on Bazel on `master`.

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/libwebrtc-livekit.txt`, the acceptance list below
- `scripts/webrtc-prebuilt.test.ts`: failing test asserting that `bazel/libwebrtc.bzl` pins the same `WEBRTC_TAG` as `.github/actions/webrtc-prebuilt/action.yml` and `Cargo.lock`'s `webrtc-sys-build`
- `docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md` naming `packages/tddy-livekit-testkit/tests/livekit_testkit_integration.rs` (Docker LiveKit server container)
- Red reason: the listed packages have no `BUILD.bazel` yet (`no such package`), and any new Cargo/Bun guard test fails for its own missing implementation. `/green` implements this node in this same PR until the list passes.

## Green wave

**Wave:** 1 of 6
**Greenable independently:** yes — root node; all its workspace dependencies are already on `master`
**Concurrent with:** none (root of the streak; unblocks Wave 2: `n2`, `n3`, `n4`)
**Blocks:** `n2`, `n3`, `n4` directly (and `n5`–`n10` transitively)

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
- Wave 1: `n1` (9)
- Wave 2: `n2` (6), `n3` (6), `n4` (0)
- Wave 3: `n5` (4), `n6` (0)
- Wave 4: `n7` (2), `n8` (2)
- Wave 5: `n9` (1)
- Wave 6: `n10` (0)

Flattening: `n3` above `n2`, `n4` above `n3`, `n6` above `n5`, and `n8` above `n7` only because `gh stack` is linear — each wave's members can be greened concurrently once their wave's dependencies are green.

## Scope

- [ ] Bazel targets for `tddy-livekit`, `tddy-livekit-testkit` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/libwebrtc-livekit.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Root `BUILD.bazel` updated (`_OFF_BAZEL` → `_ON_BAZEL`) and `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green
- [ ] Every excluded test recorded in its crate's TODO with the real cause it failed for when run
- [ ] Lessons recorded in `.agents/skills/migration-to-bazel/SKILL.md`
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

On `master`, `tddy-livekit`, `tddy-livekit-testkit` are in `_OFF_BAZEL` in root `BUILD.bazel` with no `BUILD.bazel` of their own. All 116 earlier workspace crates are on Bazel (`#bazel-rust` + `#bazel-rust-2`).

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt` and `scripts/bazel-acceptance.sh --all` exit 0 outside nix; `tddy-livekit`, `tddy-livekit-testkit` live in `_ON_BAZEL` in root `BUILD.bazel`; any tests unblocked in already-on-Bazel crates are re-enabled and passing; cargo and CI are unchanged and green.

### Delta

| Crate | `lib` | `bins` | Cargo-resolved features | Workspace `deps` | Workspace `dev_deps` | Integration tests (initial screen) |
|---|---|---|---|---|---|---|
| [`tddy-livekit`](../../../packages/tddy-livekit/) | `True` | — | — | `tddy-changeset`, `tddy-fs`, `tddy-limits`, `tddy-room-client`, `tddy-rpc`, `tddy-service` | `tddy-core`, `tddy-fs`, `tddy-rpc`, `tddy-service`, `tddy-testing-commons`, `tddy-workflow-recipes` | 4 incl / 0 excl |
| [`tddy-livekit-testkit`](../../../packages/tddy-livekit-testkit/) | `True` | — | — | — | — | 2 incl / 1 excl |

#### Re-enabled tests in already-on-Bazel crates (Lesson 38)

| Crate | Target re-enabled | Previously excluded in | TODO |
|---|---|---|---|
| `tddy-screen-sharing` | `test  //packages/tddy-screen-sharing:tddy-screen-sharing-unit` | bazel/acceptance/sandbox-runner.txt (unit_tests = False removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-screen-sharing.md` |
| `tddy-session-files` | `test  //packages/tddy-session-files:test-context_file_frames_unit` | bazel/acceptance/session-crates.txt (excluded line removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-session-files.md` |
| `tddy-worktree-service` | `test  //packages/tddy-worktree-service:tddy-worktree-service-unit` | bazel/acceptance/daemon-kernel.txt (unit_tests = False removed) | `docs/dev/todo/2026-12-22-bazel-tests-tddy-worktree-service.md` |


## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [x] Confirm baseline on `master`: `./dev bun test ./scripts/webrtc-prebuilt.test.ts` fails only on the two new Bazel pin-drift tests; `scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt` fails on missing `//packages/tddy-livekit` and `//packages/tddy-livekit-testkit` packages (and `excluded` check passes).
2. [x] `MODULE.bazel` (own commit): add `bazel_dep` for `platforms` and `rules_cc` (operator-approved 2026-12-23), and invoke the module extension `libwebrtc = use_extension("//bazel:libwebrtc.bzl", "libwebrtc"); use_repo(libwebrtc, "libwebrtc_mac_arm64", "libwebrtc_mac_x64", "libwebrtc_linux_x64", "libwebrtc_linux_arm64")`.
3. [x] `bazel/libwebrtc.bzl` + `bazel/BUILD.bazel`: define `WEBRTC_TAG = "webrtc-a545de4"` (matching `scripts/webrtc-prebuilt.test.ts`), the 4 pinned `http_archive`s (`mac-arm64`, `mac-x64`, `linux-x64`, `linux-arm64` with verified SHA256 digests and `build_file_content` exposing `files` + `cc_import(name = "webrtc_static", static_library = "lib/libwebrtc.a")`), `//bazel:libwebrtc` exposing `WEBRTC_DIR` via `TemplateVariableInfo` (`select()` over `@platforms//os` + `@platforms//cpu`, following `bazel/cmake.bzl` Lesson 55), and `//bazel:libwebrtc_lib` `alias` selecting `@libwebrtc_*//:webrtc_static`. Verify `./dev bun test ./scripts/webrtc-prebuilt.test.ts` passes (6/6). **Done as: `cc_import` dropped** — `libwebrtc.a` is not a Bazel target any more (see step 4).
4. [x] `MODULE.bazel` `crate.annotation(crate = "webrtc-sys", ...)`: pass `build_script_data = ["@@//bazel:libwebrtc"]`, `build_script_toolchains = ["@@//bazel:libwebrtc"]`, `build_script_env = {"LK_CUSTOM_WEBRTC": "$${pwd}/$(WEBRTC_DIR)"}`, and `deps = ["@@//bazel:libwebrtc_lib"]` so `libwebrtc.a` reaches downstream linker sandboxes. Verify with `bazel aquery 'mnemonic("CargoBuildScriptRun", ...)'` that `LK_CUSTOM_WEBRTC` points into the pinned external repo and never downloads from the network; confirm negative control (removing `LK_CUSTOM_WEBRTC` fails cleanly without network). **Done differently:** `deps = ["@@//bazel:libwebrtc_lib"]` was wrong — rustc bundles `libwebrtc.a` into the `webrtc_sys` rlib, so a second copy on every dependent's link gave 794 duplicate symbols (and `-ObjC` loaded objects without their frameworks); the archive is `compile_data` of `webrtc-sys` instead (lesson 58). Also in the annotation: `CXXFLAGS=-std=c++20`, a per-crate patch that drops two dangling `OUT_DIR` symlinks, and a `cxx` annotation overriding `cxx_cc` (Xcode SDK include check). The negative control fails cleanly only with `--sandbox_default_allow_network=false` (otherwise the script downloads).
5. [x] macOS `-ObjC`: ensure binaries and tests linking `tddy-livekit` receive `-C link-arg=-ObjC` on macOS (`select({"@platforms//os:macos": ["-C", "link-arg=-ObjC"], "//conditions:default": []})` via `crate.annotation` or `bazel/rust.bzl`, matching `.cargo/config.toml` and `packages/tddy-livekit/build.rs`). **No `select()` needed:** `tddy-livekit`'s `build.rs` already emits `-ObjC` and it reaches every link line (`aquery`).
6. [x] Write `packages/tddy-livekit/BUILD.bazel` (`build_script = True`, deps/dev_deps from Delta) and `packages/tddy-livekit-testkit/BUILD.bazel` (export `.config/livekit-server.image` in root `BUILD.bazel`, `compile_data`, `test_data = ["//:workspace-cargo-files"]` for `livekit_tests_use_unique_rooms`, `excluded_tests = ["tests/livekit_testkit_integration.rs"]`).
7. [x] Move `tddy-livekit` and `tddy-livekit-testkit` from `_OFF_BAZEL` to `_ON_BAZEL` in root `BUILD.bazel`; verify `//packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
8. [x] Re-enable unblocked tests (Lesson 38): update `packages/tddy-screen-sharing/BUILD.bazel` (add `//packages/tddy-livekit` to `dev_deps`, remove `unit_tests = False`), `packages/tddy-session-files/BUILD.bazel` (add `//packages/tddy-livekit` to `dev_deps`, drop `excluded_tests`, remove old `excluded` line from `bazel/acceptance/session-crates.txt`), and `packages/tddy-worktree-service/BUILD.bazel` (add `//packages/tddy-livekit` to `dev_deps`, remove `unit_tests = False`, narrow its TODO).
9. [x] Negative control on `tddy-livekit:test-fs_port` (Lesson 13): plant `std::fs::read("x")` in `packages/tddy-livekit/src/lib.rs`, verify failure names the line, restore. Diff `bazel query 'kind(rust_test, //packages/tddy-livekit:all)'` and `tddy-livekit-testkit` against the acceptance list (Lessons 27, 28).
10. [x] Run `scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt` (plus `--runs_per_test=20` on `tddy-livekit:test-signal_tls` and `test-room_roster_deadline`), then `scripts/bazel-acceptance.sh --all`.
11. [x] Update `docs/dev/todo/2026-12-22-bazel-livekit-webrtc.md` and `2026-12-22-bazel-rust-3-native-sdks.md` (drop moved crate rows), document Linux `webrtc-sys` prerequisites (`clang++ >= 21`, `glib-2.0`/`gobject-2.0`/`gio-2.0` headers) in `docs/dev/guides/bazel.md`, and record lessons in `.agents/skills/migration-to-bazel/SKILL.md`.
12. [ ] Run `./dev bun test ./scripts/webrtc-prebuilt.test.ts` and `./test -p tddy-livekit -p tddy-livekit-testkit`, commit, and push.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`, plus scoped cargo/Bun tests for any Rust or script change this node introduces.
**Why this level:** the deliverable is a build layer; its observable behaviour is that every listed target builds and passes inside Bazel's sandbox with no nix on `PATH`.
**Regression:** `scripts/bazel-acceptance.sh --all` re-runs every earlier list; CI's cargo run proves nothing in cargo broke.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt` (exit 0 on macOS outside nix), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-23):**
- `./dev bun test ./scripts/webrtc-prebuilt.test.ts` → `4 pass, 2 fail`: both new Bazel pin-drift tests fail at `expect(existsSync(bzlPath)).toBe(true)` (`Expected: true, Received: false`) because `bazel/libwebrtc.bzl` does not exist yet.
- `bazel/acceptance/libwebrtc-livekit.txt` (`2 build`, `11 test`, `1 excluded`): syntax and `excluded` TODO validation pass (`problems=0` against `docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md`); `packages/tddy-livekit/BUILD.bazel` and `packages/tddy-livekit-testkit/BUILD.bazel` do not exist yet (`no such package` under `scripts/bazel-acceptance.sh` on the macOS `/green` host, per operator decision A3).

`bazel/acceptance/libwebrtc-livekit.txt`:

```
# build(bazel): pin prebuilt libwebrtc and build tddy-livekit and tddy-livekit-testkit (#bazel-rust-3 1/10)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/libwebrtc-livekit.txt
build //packages/tddy-livekit:tddy-livekit
test  //packages/tddy-livekit:tddy-livekit-unit
test  //packages/tddy-livekit:test-fs_port
test  //packages/tddy-livekit:test-participant_metadata_unit
test  //packages/tddy-livekit:test-room_roster_deadline
test  //packages/tddy-livekit:test-signal_tls
build //packages/tddy-livekit-testkit:tddy-livekit-testkit
test  //packages/tddy-livekit-testkit:tddy-livekit-testkit-unit
test  //packages/tddy-livekit-testkit:test-livekit_tests_use_unique_rooms
test  //packages/tddy-livekit-testkit:test-unique_room
excluded packages/tddy-livekit-testkit/tests/livekit_testkit_integration.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md
test  //packages/tddy-screen-sharing:tddy-screen-sharing-unit
test  //packages/tddy-session-files:test-context_file_frames_unit
test  //packages/tddy-worktree-service:tddy-worktree-service-unit
```

### Initially screened excluded tests

- `packages/tddy-livekit-testkit/tests/livekit_testkit_integration.rs` — docker-livekit-container (`docs/dev/todo/2026-12-22-bazel-tests-tddy-livekit-testkit.md`)

### Links revised in pass 2

- **No link changed** for `n1` (`#1339`): verified root node on `master` with all workspace dependencies already on Bazel; the Bun pin-drift tests and acceptance list introduce no new dependency edge. Note refined in Green steps 2–3: Bazel 9 bzlmod cannot `load()` workspace `.bzl` files from `MODULE.bazel`, so `bazel/libwebrtc.bzl` is wired via `use_extension("//bazel:libwebrtc.bzl", "libwebrtc")`.

## Decisions & trade-offs

- **Operator decisions (2026-12-23):**
  1. **10-node linear stack (`stack libwebrtc-livekit`):** keep all 20 remaining crates in one `#bazel-rust-3` stack so `_OFF_BAZEL` reaches 0 at `n10`, accepting the flattening cost of leaves `n4` and `n6` inside Waves 2 and 3.
  2. **External `MODULE.bazel` dependencies approved (`n1`):** `http_archive` for the 4 pinned `webrtc-a545de4` prebuilt `libwebrtc` zips (`github.com/livekit/rust-sdks`) + BCR `platforms` and `rules_cc` (zero new Cargo crates).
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

- [x] Record initial discovery (`2026-12-23-bazel-rust-3-libwebrtc-livekit-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved by operator, 2026-12-23)
- [x] TDD Red — write failing unit/integration tests (Bun pin-drift tests in `scripts/webrtc-prebuilt.test.ts` + Bazel acceptance list)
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
