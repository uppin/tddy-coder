# 2026-12-26 — A `#forcebazel` run shows its result on the pull request

**Problem.** `#forcebazel` (#1420) started Bazel on a pull request's head, and the pull request never showed it.
GitHub leaves the checks of a dispatched run out of a pull request's checks, although they attach to its head
commit. Seen on #1418 (run 51945974624), and on an older commit whose dispatched CI run had passed: 33 entries in its
rollup, none from that run. The guide said otherwise, for `#forcebuild` too.

**Change.** `forcebazel.yml` posts the commit status `Bazel` on the head: pending when it dispatches, and the run's
result when it ends. The second half is a `workflow_run` job in the same file, so it runs from `master` and works for
branches whose own `bazel.yml` is older. A run that a second request replaced posts nothing.

`scripts/forcebazel.test.ts` runs the workflow's shell steps with a recorder in place of `gh`. The guide now says what
`#forcebuild` shows and what it does not; its behaviour is unchanged.

Guide: [ci.md § Bazel check](../guides/ci.md#bazel-check), [§ Draft PRs](../guides/ci.md#draft-prs).
