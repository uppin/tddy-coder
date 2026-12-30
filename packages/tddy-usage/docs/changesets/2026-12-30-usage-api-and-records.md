# 2026-12-30 — `api/` carries the binding model and the accounting port

**Type:** Refactor · PR [#1598](https://github.com/uppin/tddy-coder/pull/1598) (`#flat-t4` 26)

The values callers name are in `api/`, the session files' codecs in `records/`, and `FileUsage`
implements `UsageAccounting` over the evaluation. Cross-package entry:
[`docs/dev/changesets/2026-12-30-flat-t4-usage-api.md`](../../../../docs/dev/changesets/2026-12-30-flat-t4-usage-api.md).
