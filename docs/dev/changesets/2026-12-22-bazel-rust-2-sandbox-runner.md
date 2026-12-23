# 2026-12-22 — Bazel: sandbox-runner

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 12/19 (`sandbox-runner`, #1313, stack `sibling-sources` position 6 of 10, on `feature/bazel-rust-2/workflow-recipes`)

- **5 crates on Bazel**, each a `packages/<crate>/BUILD.bazel` of one `tddy_rust_crate` call with `deps` and `dev_deps` taken from `cargo metadata` (only dependencies that are on Bazel):
  `tddy-model-registry`, `tddy-sandbox-runner` (`bins = {"tddy-sandbox-runner": "src/main.rs"}`; its tests start it through `test_bins`), `tddy-screen-sharing`, `tddy-sandbox-darwin` (also `test_bins` for the runner)
  and `tddy-sandbox-testkit`. They moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel` (n1's rule). No build script, no macro option added.
- **32 test targets, 4 test files left out.** The plan excluded 13 files; 9 passed as they were (`model_registry_store_unit`, `runner_cli_surface`, all five of `tddy-screen-sharing`'s,
  `sandbox_runner_acceptance`, `secret_channel`; `dead_vnc_service_removed` with `test_data = ["//:workspace-cargo-files"]`). Left out: `tddy-model-registry`'s `model_registry_service_acceptance` (`tddy-daemon` and
  `tddy-session-lifecycle` are off Bazel), `tddy-sandbox-darwin`'s `profile_loopback_validity` and `seatbelt_confinement_acceptance` (a second seatbelt profile is refused inside Bazel's sandbox: `sandbox_apply: Operation not permitted`),
  and its `sandbox_runner_behavior_acceptance` (2 of 3 pass; the demo-tui test fails with no text, also through `bazel run`, so not the test sandbox; the cause is not found and its TODO says what to run).
  `tddy-model-registry` and `tddy-screen-sharing` keep `unit_tests = False` (`tddy-daemon`, `tddy-livekit` off Bazel). Three TODOs rewritten, `tddy-sandbox-runner`'s deleted.
- **List:** `bazel/acceptance/sandbox-runner.txt` (32 `test` lines, 6 `build`, 4 `excluded`); `scripts/bazel-acceptance.sh --all` passes (23 lists, 808 tests).
- **Stressed** (sandboxed, uncached, load 30-55): all 32 targets 5x found one flake, `bridge_readiness_acceptance` (below); after the fix `tddy-screen-sharing`'s 10 targets 20x each: 0 failures.
- **One Rust change:** `tddy-screen-sharing`'s `tests/common/mod.rs` `A_START_FINISHES_WITHIN` goes from 20 s to 90 s. It is a guard against a start that never ends, not an assertion about speed; a start that waits 5 s for a bridge that never reports took 6.5 to
  14 s over 20 runs on a loaded host and failed 1 run in 5 of the suite at 20 s. Skill lesson 51.
