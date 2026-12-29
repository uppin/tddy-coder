# 2026-12-29 — The Storybook's end-to-end specs run on CI

**Type:** Feature

- `tddy_storybook_specs` in `bazel/web.bzl` declares `//packages/tddy-web:storybook-specs`: `storybook.cy.ts`,
  `terminal-stories.cy.ts`, `terminal-scroll-modes-stories.cy.ts` and `terminal-view-cap-stories.cy.ts` in one Cypress
  process against the built `//packages/tddy-storybook:static`.
- The component driver runs it too: with `STORYBOOK_STATIC` set it serves that directory on 127.0.0.1 and gives
  Cypress the address as `baseUrl`. `packages/tddy-web/cypress.storybook.config.ts` starts no other program.
- One of the `Web test shard` jobs runs it, started by a change that affects `tddy-storybook` or `tddy-web`.
- A broken story fails the target with its spec named, tried by hand.
