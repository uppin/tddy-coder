# PRD: Bazel for the Rust crates, streak 3 — build tddy-session-lifecycle with Bazel

**Date**: 2026-12-23
**PRD type**: Feature (development build infrastructure)
**Status**: Draft — `#bazel-rust-3 5/10`

## Affected features

- Repository build (developer tooling): the host-only Bazel build of the Rust workspace beside nix + cargo
  ([`docs/ft/build/bazel.md`](../bazel.md)). No product feature changes; `tddy-build` (the product's own engine) is
  unaffected.

## Summary

Move `tddy-session-lifecycle` (51 workspace deps, 143 integration tests + unit tests) onto Bazel with its full `dev_deps` and `test_bins`, and re-enable the already-on-Bazel tests waiting on it in `tddy-tool-engine` (`tool_engine_acceptance.rs`) and `tddy-worktree-service` (`branch_owner_unit.rs`, `remote_git_relay_acceptance.rs`).

## Background

The operator's goal is all of the repository's Rust code on Bazel, with every exclusion a backlog to burn down
(2026-12-22). `#bazel-rust` (PRs #1292–#1304) and `#bazel-rust-2` (PRs #1306–#1338) put 116 workspace crates on
Bazel, leaving 20 crates behind LiveKit/webrtc (`webrtc-sys`'s prebuilt `libwebrtc`) and Tauri Desktop
(`packages/tddy-desktop/src-tauri`). Streak `#bazel-rust-3` moves all 20 remaining crates onto Bazel across 10
independently mergeable PRs in one linear stack (`stack libwebrtc-livekit`).

## Proposed changes

**Changing:** `tddy-session-lifecycle` — moved onto Bazel via `tddy_rust_crate` (and any unblocked tests in already-on-Bazel
crates re-enabled).

**Staying the same:** every `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test`, `./dev`, `.cargo/config.toml`, CI
workflows, and the crates' Rust sources except where the changeset's Responsibility explicitly names a Bazel-required
adaptation (each kept cargo-green with its own cargo test).

## Impact analysis

- **Technical:** Bazel files (and any explicitly scoped Rust/script adaptations); a Bazel-only diff runs the full
  cargo CI (`scripts/ci-web-only.ts` fails closed), proving nothing in cargo broke.
- **Users / developers:** none unless they run Bazel (`scripts/bazel-acceptance.sh`).

## Implementation plan

See the changeset `docs/dev/1-WIP/2026-12-23-bazel-rust-3-session-lifecycle.md` (§ Green steps).

## Flat-dependency policy alignment (2026-12-25)

Re-planned against `#1357` (`cfc7ccc56c`, `docs/dev/guides/flat-dependencies.md`):
- **Cuts forbidden production edge `tddy-session-lifecycle` → `tddy-test-hosts`** (`pub mod test_util`), moving `tddy-test-hosts` to `[dev-dependencies]` and injecting `ToolHost` into `coding_agents_with_binaries_over`.
- Adds `//packages/tddy-session-lifecycle/api` (`interface` by name; added to `FLAT_DEPENDENCY_PACKAGES`).
- Adds `wiring_tests_only` (`testonly = True`) part `packages/tddy-session-lifecycle/whole/tools-cli-tests/` for `cli_spec_features_acceptance.rs` (needs `tddy-tools-cli` wiring binary), `tool_session_host_socket.rs` (`tddy-coder`), and `session_sync_livekit_acceptance.rs` (`tddy-session-sync`), avoiding any `deep_module` → `wiring` `test_bins` edge and cutting `P283`, `P301` (dead `tddy-semantic-index`), and `P307` (+ `MAY_STAY`).
- Clears `waits_for: "#1343"` on the remaining 44 rows (including `T22` on `tddy-model-registry`, `T44` on `tddy-tool-engine`, `T55` on `tddy-worktree-service`).
- Documents Rule 10 size counts (`tddy-session-lifecycle` 18,982 prod / 54,253 test, shrinking slightly; `none` here, split order tracked in `docs/dev/todo/2026-12-25-flat-dependencies-split-order.md`) and adds `guard_test` + `lines_test` to the acceptance list.

## Acceptance criteria

- [ ] `scripts/bazel-acceptance.sh bazel/acceptance/session-lifecycle.txt` exits 0 on a macOS host with no nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` exits 0 (no earlier list regressed)
- [ ] Every test left out is recorded in its crate's `docs/dev/todo/` file with the real cause it failed for
- [ ] The PR's cargo CI is green
- [ ] `scripts/flat-dependencies-check.sh` (`//tools/flat-dependencies:guard_test` and `:lines_test`) exits 0
