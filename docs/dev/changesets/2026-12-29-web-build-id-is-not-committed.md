# 2026-12-29 — A web build no longer rewrites the committed build id

**Type:** Fix

- `packages/tddy-web/src/buildId.ts` is a hand-written source that holds `development`, which the dev server and the
  tests show. No build writes it.
- `bun run build` uses `vite.build.config.ts`, which serves that module with the time of the build
  (`scripts/build-id-plugin.ts`). The generator `gen-build-id.mjs` and the `prebuild` script are removed.
- The Bazel bundle keeps its id, a hash of the sources; `vite.config.ts` is as it was.
- Closes the backlog entry "`packages/tddy-web/src/buildId.ts` is a committed build artifact"
  (2026-09-10-buildid-ts-is-a-committed-build-artifact).
