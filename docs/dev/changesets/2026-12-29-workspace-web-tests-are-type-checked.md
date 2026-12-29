# 2026-12-29 — The tests of tddy-workspace-web are type-checked

**Type:** Fix

- `//packages/tddy-workspace-web:types_tests` exists: the package's tests, Cypress specs and support type-check, and
  `Web lint` builds the target. The package is off the list of packages whose tests are not type-checked.
- The in-memory backends answer with generated messages, built with `create(<Schema>, …)`, where they answered with
  plain objects. The answers the specs repeat are in `cypress/support/rpc/projectResponses.ts`.
- The fixture builders build messages too, so none casts a partial object to a message type.

## Backlog

Closed: *tddy-workspace-web's Cypress support does not typecheck, so its BUILD.bazel declares the tests not
type-checked* (`2026-11-07-workspace-web-specs-do-not-typecheck`).
