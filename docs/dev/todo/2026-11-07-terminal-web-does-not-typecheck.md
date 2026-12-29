# 2026-11-07 — tddy-terminal-web's tests do not typecheck, so its BUILD.bazel declares the tests not type-checked

**Category:** Lint gate gap
**Source:** `#web-split` 8/17 (PR #845), first `Web lint` run on the package

`tsc` over the package's tests, specs and support reports **18** errors in 9 files, 2 of them TS2307 (measured
2026-12-29). Among them:

- `MobileTerminalUploadButton`, `TerminalDropInsertHostPath`, `TerminalFileDropUpload`, `TerminalNativeFileDrop`
  specs: `{ hostPath }` plain objects where `UploadSessionFileChunkResponse` is expected.
- `src/lib/remoteTerminateConfirm.test.ts`: a hand-built `window` and a `delete` of a required member.
- `src/rpc/terminalFeed.test.ts`: `requestSnapshot` read from a feed options type that lacks it.

**Why deferred:** test-support typing, not a package move.

**What closing it takes:** fix the errors (typed fixtures with `create(<Schema>, …)`), then delete `tests_not_type_checked` from
`packages/tddy-terminal-web/BUILD.bazel` and the package's name from `TESTS_NOT_TYPE_CHECKED` in
`scripts/bazel-web-packages.test.ts`.

**How to measure:** take `tests_not_type_checked` out of `packages/tddy-terminal-web/BUILD.bazel` and build
`//packages/tddy-terminal-web:types_tests`.
