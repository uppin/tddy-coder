# 2026-12-26 — The `Bazel` check runs the tests that need tmux, ssh, ripgrep, host root or cgroups

**Type:** Feature (build infrastructure)
**PR:** [#1399](https://github.com/uppin/tddy-coder/pull/1399) · **Branch:** `feature/bazel-only-rust/capability-tests`

- **`scripts/bazel-acceptance.sh --capabilities <tag,…>`** runs the named `nonhermetic-test` sets after the hermetic
  run, each with its `--config`. A missing host tool fails the run before Bazel starts.
- **A skip is a failure there.** A test of a named set that prints `SKIP: <why>` and returns, and a target that leaves
  no log, fail the run, which names them.
- **The `Bazel` check** names `host-tools`, `host-root` and `cgroups`: it installs tmux, OpenSSH and ripgrep, allows
  unprivileged user namespaces and runs inside a delegated cgroup unit.
- **Every test file that was left out for one of these** is a Bazel target.
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md),
  [`docs/dev/guides/ci.md`](../../../dev/guides/ci.md), and lesson 84 in `.agents/skills/migration-to-bazel/SKILL.md`.
