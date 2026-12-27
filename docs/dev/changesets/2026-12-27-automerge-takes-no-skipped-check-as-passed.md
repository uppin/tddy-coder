# 2026-12-27 — `#automerge` takes no skipped check as passed

- `#automerge` merges at once only when the last run of every required check on the current head succeeded. In every
  other case it arms auto-merge (`scripts/automerge.ts`).
- Before, a PR that was just marked ready still showed its draft's skipped checks, and the workflow tried to merge it
  while its first real run was compiling. The rules of `master` refused that on #1452.
