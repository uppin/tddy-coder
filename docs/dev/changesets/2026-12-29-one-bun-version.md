# 2026-12-29 — Every workflow runs the bun that Bazel pins

**Type:** CI

- Every `oven-sh/setup-bun` step names `bun` 1.3.11, the version of `MODULE.bazel` and of the nix shell. The steps named
  no version and installed the newest release, 1.5.0 at the time.
- `scripts/bazel-ci.test.ts` fails when a workflow or an action installs another version.
