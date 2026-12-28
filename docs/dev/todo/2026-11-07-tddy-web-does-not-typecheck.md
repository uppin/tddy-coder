# 2026-11-07 — the Cypress specs of tddy-web do not type-check

**Category:** Lint gate gap
**Source:** `#web-split` 6/17 (PR #843), web CI redesign

`tsc --noEmit` in `packages/tddy-web` reported about 1,300 errors. The code that ships is clean since 2026-12-28 and
`Web lint` checks it. The errors left are in the Cypress specs and their support, so the `BUILD.bazel` passes
`tests_not_type_checked` and the package has no `:types_tests`.

**Why deferred:** the errors predate the split of the package and are spread over most of the specs.

**What closing it takes:** fix the errors, then delete `tests_not_type_checked` from `packages/tddy-web/BUILD.bazel` and the
package's name from `TESTS_NOT_TYPE_CHECKED` in `scripts/bazel-web-packages.test.ts`.
