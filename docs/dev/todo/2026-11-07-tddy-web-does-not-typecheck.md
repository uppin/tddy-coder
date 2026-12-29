# 2026-11-07 — the Cypress specs of tddy-web do not type-check

**Category:** Lint gate gap
**Source:** `#web-split` 6/17 (PR #843), web CI redesign

`tsc` over the package's tests, specs and support reports **216** errors in 62 files, 116 TS2339 and 53 TS2322
(measured 2026-12-29). The errors are in the Cypress specs and their support; the code that ships is clean and
`Web lint` checks it. The `BUILD.bazel` passes `tests_not_type_checked`, so the package has no `:types_tests`.

**Why deferred:** the errors predate the split of the package and are spread over most of the specs.

**What closing it takes:** fix the errors, give the check the types the package does not declare (below),
then delete `tests_not_type_checked` from
`packages/tddy-web/BUILD.bazel` and the package's name from `TESTS_NOT_TYPE_CHECKED` in
`scripts/bazel-web-packages.test.ts`.

**How to measure:** take `tests_not_type_checked` out of `packages/tddy-web/BUILD.bazel` and build
`//packages/tddy-web:types_tests`. The package also needs
`test_types = ["bun", "cypress"]`, and Bun's types from the root (`//:node_modules/@types/bun`), because it declares
neither. Without the Cypress types `tsc` reports about 2,000 errors that are not real.
