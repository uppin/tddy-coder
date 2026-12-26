# 2026-12-25 — Bazel for the Rust crates, streak 3 (5/12): `tddy-session-lifecycle` on Bazel

**Type:** Feature (build infrastructure)
**PR:** [#1343](https://github.com/uppin/tddy-coder/pull/1343) · **Branch:** `feature/bazel-rust-3/session-lifecycle`

- **`tddy-session-lifecycle` on Bazel:** moved from `_OFF_BAZEL` to `_ON_BAZEL`. Its `tddy-tools`/`tddy-coder`/`tddy-session-sync`
  wiring tests are in `packages/tddy-session-lifecycle/whole/tools-cli-tests`, which cut `P283`, `P301` and `P307`. The
  waiting tests of `tddy-tool-engine` and `tddy-worktree-service` are back on Bazel.
- **Host tools:** tests that run the host's `tmux`, `ssh` or `ssh-keygen` run with `bazel test --config=host-tools`.
- **tmux fixes (`tddy-cli-sessions`):** a tmux-run agent that exits at once keeps its pane (`remain-on-exit` set in the
  same tmux invocation as its window). Tmux sessions are listed under a non-UTF-8 locale too (`tmux -u list-sessions`).
- **Docs:** [`docs/ft/build/bazel.md`](../bazel.md), [`docs/dev/guides/bazel.md`](../../../dev/guides/bazel.md),
  `docs/ft/daemon/warp-cli-session.md`, `docs/ft/daemon/terminal-sessions.md`, and lesson 74 in
  `.agents/skills/migration-to-bazel/SKILL.md`.
