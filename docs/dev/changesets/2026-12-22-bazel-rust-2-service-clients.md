# 2026-12-22 — Bazel: service-clients

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 7/19 (`service-clients`, #1310, stack `sibling-sources` position 3 of 10, on `master`)

- **13 crates on Bazel**, each a `packages/<crate>/BUILD.bazel` of one `tddy_rust_crate` call with `deps` and `dev_deps` taken from `cargo metadata`:
  layer 2 `tddy-accounts`, `tddy-build-docker`, `tddy-build-rust`, `tddy-build-typescript`, `tddy-github`, `tddy-projects`, `tddy-remote-git-repo`,
  `tddy-session-sync`, `tddy-tui-testkit`; layer 3 `tddy-github-inbox`, `tddy-session-tool-client`; layer 4 `tddy-discovery`, `tddy-work-queue`. No features, no
  build scripts, no binaries, so no macro option was needed. They moved from `_OFF_BAZEL` to `_ON_BAZEL` in the root `BUILD.bazel`, so their `-cargo-files`
  join `//:workspace-cargo-files` and the satellite tests see them (n1's rule).
- **136 test targets, 2 left out.** The plan excluded 15 files; 13 passed as they were and moved to `test` lines (`example_images`, `example_workspace`,
  `example_monorepo`, `gh_stack_membership`, `project_default_branch_resolution_acceptance`, `remote_git_repo_resolution`, `mirror_acceptance`,
  `sync_acceptance`, `codebase_access_red`, `no_builtin_agents_acceptance`, `chain_health_reads_acceptance`, `commit_flow_acceptance`, and
  `git_plumbing_shape`, which needed `test_data` for the two sibling crates' sources). Left out: `tddy-tui-testkit` `virtual_tui` (imports `tddy-workflow-recipes`,
  off Bazel until `#bazel-rust-2` 10/19) and its TODO says what closes it. `tddy-work-queue` `bounded_queue_fetch` (the cold first exec of a script the test writes, 17 of 20
  sandboxed and 10 of 20 unsandboxed runs fail at load ~60) is back: its stub goes through #1308's `write_executable_script`, and its ssh-batch-mode test moves to a binary of its own with no short fetch bound (the bound, not the exec, was what a starved host tripped). Eight TODOs deleted.
- **List:** `bazel/acceptance/service-clients.txt` (138 `test` lines, 13 `build`, 1 `excluded`); `scripts/bazel-acceptance.sh --all` passes (15 lists).
- **Stressed:** all 136 targets 5x uncached, load near 57: 0 failures. Negative control on `tddy-github`'s `fs_port` guard: a planted `std::fs::read` in
  `src/lib.rs` failed the guard naming `src/lib.rs:30`; restored.
- **One test and one dev-dependency change; no flake or CI change.** `bounded_queue_fetch` writes its stub through `write_executable_script`, so `tddy-work-queue` gains the `tddy-sandbox-fixtures` dev-dependency (`Cargo.toml`, `Cargo.lock`); its ssh-batch-mode test is split into `queue_fetch_batch_mode.rs`, the clone fixture into `tests/queue_fetch_fixture/`. `tddy-work-queue`'s and `tddy-projects`' BUILD files gain the `tddy-git-exec` dependency #1318 added in Cargo only. Skill lesson 47.
