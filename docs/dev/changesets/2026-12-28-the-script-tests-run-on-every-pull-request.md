# 2026-12-28 — The tests of the CI scripts run on every pull request

- `Generated code`, which runs them, no longer waits for a change in `scripts/` or `.github/`. The tests read files all
  over the repository: a new list in `bazel/acceptance/` turned them red on `master`, and its pull request had not run
  them.
- The test of the LiveKit suites counts each suite once. A test may be in more than one acceptance list.
