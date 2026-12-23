# 2026-12-22 — Bazel: session-crates

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 17/19 (`session-crates`, #1315, stack `sibling-sources` position 8 of 10, on `feature/bazel-rust-2/vm-libs`)

- **7 crates on Bazel**, each a `packages/<crate>/BUILD.bazel` of one `tddy_rust_crate` call: `tddy-daemon-sandbox` (`test_bins` for the runner, `test_data` and `CARGO` for a `cargo metadata` test), `tddy-session-files`, `tddy-integration-tests` (`lib = False`, tests only), `tddy-bsp`, `tddy-demo-runner`,
  `tddy-session-activity` and `tddy-session-agents`. They moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel`.
- **Macro (`bazel/rust.bzl`), three additions:** a package with neither library nor binary is tests only; `test_compile_data` (a sibling's `-cargo-files` for an `include_str!` of its sources, `test-<stem>` targets only);
  `test_bins` also sets `CARGO_BIN_EXE_<bin>` in the run environment, for tests that read it with `var_os`.
- **112 test targets, 49 test files left out.** Of 63 planned exclusions 14 passed as they were. Left out: 39 `tddy-integration-tests` files (`tests/common/mod.rs` uses `tddy_coder`), three more that call the host's `git` directly (`chain_pr_base_acceptance`, `session_chain_acceptance`, `worktree_acceptance`: they failed 1 to 3 of 5 stress runs under load), `tddy-session-files`'s `context_file_frames_unit` (`tddy_livekit`),
  and six `tddy-daemon-sandbox` files: three with a seatbelt profile of their own (exit 71; `hermetic_build_action_acceptance` passes through `bazel run`), one needing the host's `rg`, `sandbox_runner_stdio_acceptance` (unix socket path over 104 bytes) and
  `sandbox_session_stdio_acceptance` (includes `tddy-agent-launch` sources, not on Bazel). `sandbox_runner_spawn_smoke` is not yet diagnosed, and its TODO says what to run. One `tddy-session-activity` unit test is skipped (serde_json `preserve_order` from workspace-wide feature resolution).
  TODOs rewritten for four crates, two deleted (`tddy-bsp`, `tddy-session-agents`); the moved crates' rows are removed from `bazel-vm-crates`, including #1314's six.
- **List:** `bazel/acceptance/session-crates.txt` (112 `test` lines, 6 `build`, 49 `excluded`); the list passes. `scripts/bazel-acceptance.sh --all` passed (25 lists, 964 tests) before the three host-git files were excluded, a subset.
- **Stressed** (sandboxed, uncached, load 45-85): all crates 5x at 3 jobs found the three host-git tests flaking and `output_parsing` failing once, because it writes fixed-name directories in the host's temp directory and parallel copies of itself collide (20 of 20 serial; Bazel does not move `TMPDIR` to `TEST_TMPDIR` on macOS). After the exclusions `tddy-integration-tests` 5x one run at a time, and the other crates' 5x run: 0 failures. `fs_port` negative control on `tddy-session-agents` (fails at `src/lib.rs:142`, restored).
- **One Rust change:** `tddy-daemon-sandbox`'s `sandbox_app_dependency_reverses` reads `CARGO` at run time (`env!("CARGO")` is not defined by Bazel). Skill lesson 53.
