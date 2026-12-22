# 2026-12-22 — Bazel: git-seam

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 3/19 (`git-seam`, #1318, bottom of the git stack, on `master`)

- **New crate `tddy-git-exec`** (std only; feature `tokio`): `git_program()`, `git_command()`, `tokio_git_command()`, `resolve_git_program()`,
  `GitProgramError` (with `From` into `io::Error`). `TDDY_GIT_BIN` is read on every call; a relative value resolves against the start directory
  captured once. 8 resolution tests and a guard (`single_resolution_point`) that scans `packages/*/src`. On Bazel with `crate_features = ["tokio"]`;
  the guard runs there too, with `test_data = ["//:workspace-cargo-files"]` (#1306, landed), and `tddy-git-exec` joins `_ON_BAZEL` in the root `BUILD.bazel`.
  Bazel negative control: a spawn planted in `tddy-fs` is named by the guard. No TODO is left for this crate.
- **176 sites rerouted, 25 crates:** agent-backend, agent-launch, code-restructuring, daemon-rpc, daemon-sandbox, e2e, git, presenter, projects,
  sandbox, session-activity, session-agents, session-files, session-lifecycle, session-split, session-sync, session-worktree, spawn,
  subagent-worktree, testing-commons, tool-engine, work-queue, workflow-recipes, worktree-service, zed-extensions. Test sites `.expect`; sites with an
  error type map to it; sites that cannot return an error keep their own failure branch.
- **API change:** `tddy_git::remote_git_command` returns `Result<Command, String>` (two callers in `tddy-work-queue` updated).
- **Bazel:** `//packages/tddy-git-exec` in `deps` (`dev_deps` for presenter and code-restructuring) of the eight crates on Bazel; `git-seam.txt`;
  `--all` passes.
- **Checked:** `cargo test -p tddy-git --no-fail-fast`: only `as_user_worktree` (macOS `/tmp` vs `/private/tmp`, known) and one `bounded_remote_git` test fail, and `bounded_remote_git` fails on plain `master` here too; `cargo check --all-targets` and `clippy -D warnings` on the 25 crates; guard negative control (planted spawn in `tddy-fs` named by the guard).
- **Also:** an unused `tddy_fs::Fs as _` import in `tddy-session-activity` that clippy refused is removed. Skill lesson 45.
- **Not caused here:** `tddy-agent-backend`'s `headless_driver_acceptance` and `headless_renderer_port` fail sandboxed under host load on plain `master`
  too (cold exec of a fresh script); fixed in #1308.
