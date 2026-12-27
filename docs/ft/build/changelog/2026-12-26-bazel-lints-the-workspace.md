# 2026-12-26 — Bazel lints every Rust target

`scripts/bazel-lint.sh` runs clippy, with every warning denied, and rustfmt over every Rust target through Bazel, and
the `Bazel lint` job of the `Bazel` check runs it. cargo's `Rust lint` stays the required check. See
[bazel.md](../bazel.md) and [the lint guide](../../../dev/guides/bazel.md#lint).
