# 2026-12-28 — `Generated code` is a required check

**Type:** CI

- **The `master` ruleset requires `Generated code`** (operator). A pull request with auto-merge now waits for the tests
  of the CI scripts too.
- **The check is a job of its own**, the result of the job `Check generated code and test the CI scripts`. Before, the
  skipped job of a draft carried the required name, and GitHub takes a skipped check as passed. A cancelled run left a
  red check under that name beside the result of the run that replaced it. Now the cancelled run reports
  `Generated code (cancelled run)`, and a draft has no check of the name. The Rust checks already work this way.
- `docs/dev/guides/ci.md` and the agents' commands list the four checks the ruleset requires today. The web checks are
  not among them while they are switched off.
