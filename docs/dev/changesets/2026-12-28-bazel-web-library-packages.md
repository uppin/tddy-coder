# 2026-12-28 — Every web package type-checks and runs its unit tests with Bazel

**Type:** Feature

- All 18 web packages call `tddy_web_package`. New targets: `:types_tests` and `:code_for_tests`.
- A package compiles against the declarations of the packages it uses, never their code. `:code` is visible to its own
  package, `tddy-web` and `tddy-storybook`; `//tools/web-dependencies:guard_test` judges the whole graph.
- The check `Web lint` is back, as a Bazel build in `bazel-web.yml`. `scripts/web-lint-exclusions.json` is gone:
  `tests_not_type_checked` in a `BUILD.bazel` names the backlog entry, and a test keeps the list from growing.
- The code `tddy-web` ships is type-checked for the first time. Five errors were fixed; none changed what runs.
- `terminal-web`: the engine's Cypress suites moved from `src/engine/` to `cypress/support/`.
