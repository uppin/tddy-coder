# 2026-12-25 — Flat-dependency policy, `:api` subpackages, and the Bazel guard

137 Rust workspace crates measured, classified (`tools/flat-dependencies/crates.json`) and locked
(`tools/flat-dependencies/allowlist.json`: **597 production + 70 test-only rows**, `MAY_STAY` lock in
`guard_test.py` — rows only shrink, retired numbers are never reused). The policy
(`docs/dev/guides/flat-dependencies.md`) judges every target by its package: a deep module reaches
another implementation only through its `:api`, and a `genquery` guard fails any edge or row that
breaks it.

`bazel/rust.bzl` grew `tddy_rust_api` and `tddy_rust_crate(has_api, testonly)` (every `rust_test`
unconditionally `testonly`); proved end to end on `tddy-credentials/api` →
`tddy-credential-sync/api` → `tddy-accounts`, with the diamond-wiring test and a line counter
(`lines.py`). Split PR 2's `tddy-fs-testing` joins as a library for tests, and split PR 1 deletes `tddy-test-hosts`
(fixtures folded into `tddy-actions`); all 15 edges no row may hold are cut and the guard is 43/43.
`scripts/flat-dependencies-check.sh` prints the size list even when the guard fails.

Full record: [`2026-12-24-flat-dependencies-policy`](../../dev/changesets/2026-12-24-flat-dependencies-policy.md).
