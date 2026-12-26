# 2026-12-25 — A change to the disk adapter no longer rebuilds the workflow recipes, discovery and coding-subagent

**Product area:** build

The workflow recipes, discovery and coding-subagent crates depend on the filesystem port (`tddy-fs-contract`)
instead of on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes. Behaviour is unchanged.
