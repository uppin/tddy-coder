# 2026-12-22 — Bazel: git-stub-local

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 8/19 (`git-stub-local`, #1320, stack `git-stub` position 1, on master)

- **`packages/tddy-git-stub` (new):** a Rust binary (`tddy-git-stub`) implementing the git CLI contract over a real `.git` layout with git's object ids and an uncompressed object store. Subcommands:
  `init config add commit status log show rev-parse branch checkout switch symbolic-ref for-each-ref update-ref show-ref cat-file ls-files ls-tree write-tree commit-tree reset clean mv rm worktree`, `--version`,
  a scratch `GIT_INDEX_FILE`, `core.hooksPath=/dev/null`. Anything else, or an unknown `GIT_*` variable, exits 2 with `tddy-git-stub: unsupported: git <argv>`; it never spawns a process (a guard scans `src/`).
  Conformance: 17 scenarios replayed against goldens recorded from real git by `record-goldens.sh` (stdout and exit code), error wording pinned in `tests/local_errors.rs`, refusals in `tests/refusal.rs`.
- **`tddy_workspace_bins::git_stub`** (re-exported as `tddy_testing_commons::git_stub`): `command()` / `program()` (reads `TDDY_GIT_BIN`, else the built stub; panics naming `cargo build -p tddy-git-stub`, never `git` on
  `PATH`), `host_git_until(node)` (lends the host git to one marked test at a time) and its guard. It lives in the dependency-free `tddy-workspace-bins` because a crate `tddy-testing-commons` depends on cannot take
  `tddy-testing-commons` as a dev-dependency on Bazel.
- **190 test files in 26 crates** spawn git through the helper instead of `Command::new("git")`; the crates gain `tddy-workspace-bins` as a dev-dependency (`Cargo.toml`, `Cargo.lock`, `BUILD.bazel`).
- **Markers:** 1335 tests carry `host_git_until("git-stub-remotes" | "git-stub-diff" | "git-stub-merge")` with a `TODO(#bazel-rust-2 <node>)` line (1152 / 179 / 4), in 28 crates. Four `tddy-spawn` tests that put their own fake `git` on a child's `PATH` use `path_git_for_this_test()` instead: it unsets `TDDY_GIT_BIN` for the test, which is not a gap in the stub and carries no TODO. `tddy-testing-commons`'s
  `host_git_marker_guard` fails a test source that spawns `git` directly without one (it runs on Bazel, with `//:workspace-cargo-files`).
- **`./test` and CI:** `./test` builds `tddy-git-stub` and exports `TDDY_GIT_BIN`; CI ships it in `rust-fixture-bins` and exports the variable in the shard, e2e-archive and LiveKit legs.
- **Bazel:** `tddy_rust_crate(git_stub = True)` (default): the stub joins every test's `data` and `TDDY_GIT_BIN` is its runfiles path. `bazel/acceptance/git-stub-local.txt`. `tddy-git` `branch_worktree_resolution` and
  `tddy-agent-backend` `headless_protocol_unit`, `session_pointer` leave `excluded_tests` and their TODO rows.
- **Production, cargo-neutral:** `tddy-code-restructuring` routed four `git` spawns (`apply.rs`) through `tddy-git-exec`; they had bypassed `TDDY_GIT_BIN`.
- Skill lesson 48; guide § The stub git. On Bazel the tests of every crate run one at a time (`--test-threads=1`) while any `host_git_until` marker exists — `scripts/bazel-acceptance.sh --all`: 20 lists, 517 tests pass.
