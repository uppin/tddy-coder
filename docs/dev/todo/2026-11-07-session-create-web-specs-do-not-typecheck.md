# 2026-11-07 — tddy-session-create-web's specs do not typecheck, so its BUILD.bazel declares the tests not type-checked

**Category:** Lint gate gap
**Source:** `#web-split` 7/17 (PR #844), first `Web lint` run on the package

`tsc` over the package's tests, specs and support reports **274** errors in 41 files, 256 of them TS2322 (measured
2026-12-29). The create-session specs and RPC support build responses as plain objects (`{ sessions: [] }`,
`{ id, label }`, protobuf message literals without `$typeName`) where the generated message types
(`ListSessionsResponse`, `ModelInfo`, `ProjectEntry`, …) are expected. `src/` itself is clean.

**Why deferred:** fixing the fixture literals is a test-support rewrite, not a package move.

**What closing it takes:** build the fixtures with `create(<Schema>, {...})` (or typed builders in the package's
`cypress/support/rpc/`), then delete `tests_not_type_checked` from
`packages/tddy-session-create-web/BUILD.bazel` and the package's name from `TESTS_NOT_TYPE_CHECKED` in
`scripts/bazel-web-packages.test.ts`.

**How to measure:** take `tests_not_type_checked` out of `packages/tddy-session-create-web/BUILD.bazel` and build
`//packages/tddy-session-create-web:types_tests`.
