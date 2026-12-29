# 2026-11-07 — tddy-session-web's drawer-driven Cypress specs do not typecheck

**Category:** Lint gate gap (test support)
**Source:** `#web-split` 18/20 (PR #862), wrap

`tsc` over the package's tests, specs and support reports **218** errors in 63 files (measured 2026-12-29): 146
TS2322, 41 TS2345, and 17 TS2307, which are inputs the package does not declare to the check. `src/` is clean.

The errors are in the drawer-driven specs and their support: RPC handlers and fixtures returning plain objects where
generated response messages are expected (TS2322/TS2345, mostly the `PrStack*`, `Session*TargetRows*`,
`SessionInspector*` and `CreateSession*` specs and
`support/rpc/{responses,daemonSessionHostBackend,vncBackend,screenSharingBackend}.ts`), a handful of stale props or
arity, and optional fields read without a guard.

**Why deferred:** a fixture rewrite across the spec files is test-support work, not a package move.

**What closing it takes:** declare the missing inputs in `BUILD.bazel`, build responses with
`create(<method>.output, {...})` in the specs and the support backends, fix the stale props, then delete `tests_not_type_checked` from
`packages/tddy-session-web/BUILD.bazel` and the package's name from `TESTS_NOT_TYPE_CHECKED` in
`scripts/bazel-web-packages.test.ts`.

**How to measure:** take `tests_not_type_checked` out of `packages/tddy-session-web/BUILD.bazel` and build
`//packages/tddy-session-web:types_tests`.
