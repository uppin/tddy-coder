# 2026-12-27 — Standalone PRs land with `gh pr merge --auto --squash`

- Agents land a standalone PR with `gh pr merge <N> --auto --squash`, no longer with an `#automerge` comment
  (`AGENTS.md`, `docs/dev/guides/ci.md` § Automerge, and the commands and skills that gave the instruction).
- The reason: the comment's workflow merges with `GITHUB_TOKEN`, and GitHub starts no workflow for what that token
  pushes. #1451 and #1454 landed that way without a Bazel run on `master`.
- The comment itself works as before.
