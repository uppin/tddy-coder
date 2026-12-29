# 2026-12-29 — The tests of `tddy-terminal-web` type-check

**Type:** Fix

- `//packages/tddy-terminal-web:types_tests` exists, so `Web lint` compiles the package's unit tests, Cypress specs and
  their support. The package no longer declares `tests_not_type_checked`.

## Backlog

Resolved:

- *tddy-terminal-web's tests do not typecheck, so its BUILD.bazel declares the tests not type-checked*
  (`2026-11-07-terminal-web-does-not-typecheck`): the 18 errors are fixed.
