# 2026-12-04 — Cypress/Playwright/WebdriverIO config files are not typechecked

**Category:** Test infrastructure gap
**Source:** PR #1113 (`#snapshot` 1/4) CI run on head `8090beaa5`, 2026-12-04

- `cypress.config.ts` (`tddy-web`, `tddy-livekit-rpc-web`), `playwright/*.pw.ts` and
  `wdio.conf.ts` are outside every `tsconfig` `include` (e.g. `tddy-livekit-rpc-web` covers
  `src/**/*.ts` only), so a plain `ReferenceError` in their module scope or `setupNodeEvents`
  compiles clean and surfaces only when a Cypress `cy.task` fires in CI — which is how
  `repoRoot is not defined` passed `Web lint` and failed two web shards.
- A fix would put these config/fixture files under a typecheck program (`tsconfig.node.json` or a
  dedicated include list) and give the packages a `:types_tests` that covers them, catching unbound
  identifiers and type errors before a shard runs.
- Discovered fixing the `tddy-livekit-rpc-web` `getEchoServerPath` conversion in #1113; the
  immediate defect is fixed there, the coverage gap is this entry.
