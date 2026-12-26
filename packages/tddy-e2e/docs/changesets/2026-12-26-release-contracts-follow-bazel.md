# 2026-12-26 — Shipping contracts read the Bazel binary table

**Type:** Architecture Change

The script contracts check that `./release` covers a binary through `bazel/binaries.tsv` rather than through a
`cargo build -p` list. The `rpc_demo` example has a Bazel target.

Cross-package record: [changesets/](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-release-build.md).
