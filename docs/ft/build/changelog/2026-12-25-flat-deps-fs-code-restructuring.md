# 2026-12-25 — A change to the disk adapter no longer rebuilds the restructuring engine

**Product area:** build

The Rust restructuring engine depends on the filesystem port (`tddy-fs-contract`) instead of on `tddy-fs`, so Bazel no
longer rebuilds it when the disk adapter changes. Behaviour is unchanged.
