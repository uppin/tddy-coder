# 2026-12-25 — A change to the disk adapter no longer rebuilds the lowest nine crates

**Product area:** build

The filesystem port is now a package of its own (`tddy-fs-contract`), and nine low-level crates depend on it instead of
on `tddy-fs`, so Bazel no longer rebuilds them when the disk adapter changes. Behaviour is unchanged.
