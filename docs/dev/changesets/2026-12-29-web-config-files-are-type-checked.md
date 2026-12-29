# 2026-12-29 — The Cypress, Vite and Playwright configs are type-checked

**Type:** Fix

- `tddy_component_tests` in `bazel/web.bzl` declares `:types_configs` in every package with component tests: a type
  check of `cypress.config.ts`, `vite.config.ts` and what they import from the package, with the ambient types of
  Node. `Web lint` builds it by its tag. `tddy-web` adds its Playwright config and specs, and the config of
  `bun run build`, through `config_srcs`.
- `scripts/bazel-web-packages.test.ts` requires every Cypress, Vite and Playwright config of such a package to
  belong to the target.
- An unbound name in a `cypress.config.ts` fails the target, tried by hand. The config files of the 13 packages that
  have it held no type error.
