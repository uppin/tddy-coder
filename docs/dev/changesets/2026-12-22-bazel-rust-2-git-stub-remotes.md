# 2026-12-22 — Bazel: git-stub-remotes

**Type:** Feature (build infrastructure)
**Streak:** `#bazel-rust-2` 11/19 (`git-stub-remotes`, #1321, on master)

- **`tddy-git-stub` speaks local-path remotes:** `remote` (add, remove, rename, `get-url`/`set-url`, `--push`
  with `pushurl` honoured at push), `push` (incl. `-u` for slashed branches), `fetch` (full refspecs,
  `uploadpack` honoured), `clone` (progress narration), `ls-remote`, `@{upstream}` resolution and
  `read-tree -u --reset`. `ssh://` and `https://` and pack-serving verbs stay refused, loudly, so a test
  that needs them carries an explicit `host_git_until("git-stub-merge")` marker.
- **Loose objects are zlib streams** (stored blocks, no new dependency), so host git reads a repository the
  stub wrote; the reader still accepts the old raw form. Found through `tddy-git`'s `as_user_worktree` on
  Linux Bazel ("inflate: incorrect header check").
- **Markers:** every `host_git_until("git-stub-remotes")` is gone across the workspace; the SSH exec fixture's
  `git` shim runs the stub and refuses without `TDDY_GIT_BIN`. Repo-tooling scripts (`web-ci`,
  `ci-web-only`, `web-affected`) use the real git past the shim (`scripts/real-git.ts`).
- **Bazel:** the stub's remotes conformance test and the re-enabled tests join `bazel/acceptance/git-stub-remotes.txt`;
  stale `excluded` lines deleted. Skill lesson 58.
- **Left for #1325:** `start_cancel_acceptance` holds (post-checkout hook, `ssh://` clone) are marked
  `git-stub-merge`, replaced by the WorktreeCut and ProjectCloner ports.
