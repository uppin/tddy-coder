# 2026-12-25 — A change to the disk adapter no longer rebuilds six session crates

**Product area:** build

The changeset, session-catalog, session-worktree, session-actions, toolcall and Zed-extension crates depend on the
filesystem port (`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter
changes. Behaviour is unchanged.
