# 2026-11-07 — tddy-workspace-web's Cypress support does not typecheck, so its BUILD.bazel declares the tests not type-checked

**Category:** Lint gate gap (test support)
**Source:** `#web-split` 13/17 (PR #849), wrap on the redesigned `web.yml`

`tsc` over the package's tests, specs and support reports **52** errors in 10 files, 35 of them TS2322 (measured
2026-12-29). `src/` is clean. Among them:

- `cypress/support/rpc/modelRegistryBackend.ts` and `cypress/support/drivers/daemonSettingsDriver.tsx`: handlers
  return plain objects where generated response messages are expected (TS2322/TS2345).
- `ProjectLocalGh.cy.tsx`, `ProjectAccountsAcceptance.cy.tsx`, `ProjectsScreenAcceptance.cy.tsx`,
  `projectsAppPageFixtures.tsx`, `ProjectsVisibleErrorsAcceptance.cy.tsx`: the same plain-object responses, plus a
  Sinon `Agent` passed where a `Promise`-returning callback is typed.

**Why deferred:** rewriting fixtures is test-support work outside a package move.

**What closing it takes:** build responses with `create(<Schema>, {...})` in the backends, driver and fixtures, type
the Sinon stub as the callback's signature, then delete `tests_not_type_checked` from
`packages/tddy-workspace-web/BUILD.bazel` and the package's name from `TESTS_NOT_TYPE_CHECKED` in
`scripts/bazel-web-packages.test.ts`.

**How to measure:** take `tests_not_type_checked` out of `packages/tddy-workspace-web/BUILD.bazel` and build
`//packages/tddy-workspace-web:types_tests`.
