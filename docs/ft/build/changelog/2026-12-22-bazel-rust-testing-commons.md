# 2026-12-22 — Bazel builds tddy-testing-commons and re-enables the tests it blocked

`tddy-testing-commons` builds under Bazel, so the tests that were left out only because they imported it run
there: `tddy-workflow-engine`'s in-crate tests and three integration tests, `tddy-changeset`'s and
`tddy-session-actions`' one each, and the crate's own 35 in-crate tests, which run `cargo` from the Rust toolchain.
Its two sandbox modules moved into `tddy-sandbox-fixtures` (on Bazel) and `tddy-sandbox-testkit` (waits for the
protobuf-codegen crates). The aim stated for the migration is that all of the repository's code ends up on Bazel;
each remaining exclusion names what it would take. See [bazel.md](../bazel.md).
