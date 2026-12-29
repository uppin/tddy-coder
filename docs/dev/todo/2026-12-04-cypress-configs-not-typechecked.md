# 2026-12-04 — the WebdriverIO config and specs of tddy-desktop are not type-checked

**Category:** Test infrastructure gap
**Source:** PR #1113 (`#snapshot` 1/4) CI run on head `8090beaa5`, 2026-12-04

- `packages/tddy-desktop/wdio.conf.ts` and `packages/tddy-desktop/e2e/*.ts` are outside every type
  check, so an unbound name in them surfaces only when a WebdriverIO run reaches it.
- `tddy-desktop` has no Bazel web package: no `BUILD.bazel` that calls `tddy_web_package`, and no entry
  in the web package lists. Covering these files takes a type check with `_type_check` (`bazel/web.bzl`)
  over them, with Node's and WebdriverIO's ambient types and links of the npm packages they import,
  declared in a Bazel package that `Web lint` builds.
