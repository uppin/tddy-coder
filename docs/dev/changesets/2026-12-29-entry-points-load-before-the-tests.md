# 2026-12-29 — A web package's entry point loads before its boundary test is timed

**Type:** Fix

- The boundary tests of nine web packages import the package's entry point at the top of the file. They loaded it with
  `require` inside a test or a hook, so importing the whole module graph counted against a time limit: on a busy host
  the test of `tddy-workspace-web` went past bun's 5 seconds.
- `tddy-session-web` and `tddy-workqueue-web` need no 60-second budget for that load any more.
- `scripts/bazel-web-packages.test.ts` refuses a unit test of a web package that loads a module with `require`.
