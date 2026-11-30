# 2026-11-30 — Rejected GitHub tokens are remembered per login until re-sign-in

**Type:** Fix

`SessionVaults` keeps, in memory, the last GitHub 401 answer per login
(`record_github_rejection` / `github_rejection`); `retain` — what every real sign-in calls —
clears it on both the open and pending paths, and a daemon restart forgets it.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
