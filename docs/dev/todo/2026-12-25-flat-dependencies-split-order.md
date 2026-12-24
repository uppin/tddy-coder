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

## What would close it

A table *The order* in § Size of the guide, as tinker-studio has: one row per split (package, what moves, about how
many lines, why here), production code first, then tests, splits ranked above features, one refactor per package at a
time. `tddy-git-stub` already has a narrower record,
[`2026-12-24-tddy-git-stub-oversized-modules.md`](2026-12-24-tddy-git-stub-oversized-modules.md).
