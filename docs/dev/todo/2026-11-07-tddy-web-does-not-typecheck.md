# 2026-11-07 — tddy-web does not typecheck, so its BUILD.bazel declares it without a declaration target

**Category:** Lint gate gap
**Source:** `#web-split` 6/17 (PR #843), web CI redesign

`tsc --noEmit` in `packages/tddy-web` reports ~1300 pre-existing errors, so the package has no
`typecheck` script, and its BUILD.bazel passes `types_not_checked` — it gets no `:types` and no
`:declarations` — with `tests_not_type_checked` beside it for the specs. The type checks therefore
cover every web package except the app itself.

**Why deferred:** the errors predate the split and span most of the app; the `#web-split` nodes move
code out of `tddy-web`, and each new package must typecheck clean, so the count shrinks as the stack lands.

**What closing it takes:** fix the remaining errors, add `"typecheck": "tsc --noEmit"` to
`packages/tddy-web/package.json`, and remove `types_not_checked` from its BUILD.bazel so the
declaration build can come back.
