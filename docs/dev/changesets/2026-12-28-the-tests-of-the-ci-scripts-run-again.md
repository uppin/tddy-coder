# 2026-12-28 — The tests of the CI scripts run again

- The check `Generated code`, which runs them, is back on pull requests that change `scripts/` or `.github/`, and on
  pushes to `master`. The build gate says whether they do (its output `scripts`).
- Two tests in `scripts/bazel-ci.test.ts` failed under Bun 1.4.5 and passed under 1.3.14. They expected output written
  to a shared file descriptor in the captured output; they now read it from a file.
