# 2026-12-25 — Plan the order of the splits of the 11 packages over 10,000 lines

**Category:** Technical debt
**Source:** flat-dependency policy (`feature/bazel-rust-3/flat-dependencies-policy`, PR #1357) — § Size, *Packages over the limit*

## Why it was deferred

The policy of PR #1357 states the size rule and lists the packages over the limit
([`flat-dependencies.md` § Packages over the limit](../guides/flat-dependencies.md#packages-over-the-limit)),
measured with `tools/flat-dependencies/lines.py` (blank lines and comments not counted, production apart from tests,
`api/` apart). It does not plan the splits: each split is a refactor PR of its own whose plan needs the module seams,
the `:api` each part gets and the rebuild query before and after, and #1357 is the policy, not that work.

| Package | Production | Tests |
| --- | --- | --- |
| `tddy-code-restructuring` | 39,687 | 42,293 |
| `tddy-agent-launch` | 34,709 | 20,356 |
| `tddy-daemon-rpc` | 24,803 | 48,408 |
| `tddy-session-lifecycle` | 18,982 | 54,253 |
| `tddy-git-stub` | 15,894 | 1,546 |
| `tddy-tool-engine` | 11,774 | 10,548 |
| `tddy-session-activity` | 11,512 | 15,449 |
| `tddy-host-service` | 11,503 | 8,274 |
| `tddy-daemon` | 6,167 | 17,513 |
| `tddy-integration-tests` | 0 | 13,397 |
| `tddy-tools-cli` | 284 | 10,659 |

Until the order is planned, rule 10 still binds every changeset: a change to one of these packages states its lines
before and after and its treatment (ground-softening or sweep).

## Re-measure before #1357 lands

The table above was measured on master `23d90ad3d`. The two split PRs that land before #1357 move tests between
packages: #1358 moves tests out of `tddy-vm`, `tddy-sandbox-darwin`, `tddy-daemon-rpc`, `tddy-connectrpc` and
`tddy-model-registry` into `tddy-vm-testkit`, `tddy-sandbox-testkit`, `tddy-room-testkit`, `tddy-service` and
`tddy-daemon`, and test helpers out of `tddy-testing-commons` and `tddy-test-hosts`; #1359 adds `tddy-fs-testing` and
deletes `tddy-workflow`'s readers. When #1357 rebases onto them (its changeset, green step 3), re-run
`python3 tools/flat-dependencies/lines.py` and update this table and the guide's § Packages over the limit with the
date and master commit. `tddy-daemon-rpc` (tests 48,408) and `tddy-daemon` (tests 17,513) are the rows expected to
move; no package is expected to cross 10,000 lines in either direction. The allowlist is re-measured in the same step:
rows are only deleted there, never added.

## What would close it

A table *The order* in § Size of the guide, as tinker-studio has: one row per split (package, what moves, about how
many lines, why here), production code first, then tests, splits ranked above features, one refactor per package at a
time. `tddy-git-stub` already has a narrower record,
[`2026-12-24-tddy-git-stub-oversized-modules.md`](2026-12-24-tddy-git-stub-oversized-modules.md).
