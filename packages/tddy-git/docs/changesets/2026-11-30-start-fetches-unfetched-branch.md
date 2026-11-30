# 2026-11-30 — Fetch the selected branch before a work-on-selected-branch checkout

**Type:** Bug Fix

Added **fetch_selected_branch_before_checkout(repo_root, integration_base_ref, branch)** to
`remote.rs`: runs `git fetch <remote> <branch>` through `git_remote_command`, with `<remote>` taken
from the first segment of the integration base ref. The fetch always runs — it picks up a branch
pushed from another host, refreshes a stale tracking ref, and a successful fetch opportunistically
creates `refs/remotes/<remote>/<branch>`, which is what lets
`git worktree add <path> <branch>` create the local tracking branch.

When the fetch fails (offline host, deleted branch) the call succeeds only when the branch already
resolves locally as `refs/heads/<branch>` or `refs/remotes/<remote>/<branch>`; otherwise it fails
with an error naming the branch, the remote and the failed fetch. No fallback to creating a branch.
