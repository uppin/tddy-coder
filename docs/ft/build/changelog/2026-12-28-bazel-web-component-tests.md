# 2026-12-28 — Bazel runs the Cypress component specs

The component specs of twelve web packages, 426 files with 2,436 tests, are Bazel tests and run again on the pull requests
that reach them, in up to four jobs. A group of specs whose inputs did not change is not run again.

The Storybook bundle and the two suites that start Rust programs are not on Bazel yet.

See [build/bazel.md](../bazel.md).
