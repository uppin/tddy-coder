# 2026-12-30 — Usage values and port in an api, session files in a records library

**Type:** Refactor

PR #1598 (`#flat-t4` 26) takes eight deep modules off `tddy-usage`'s implementation, without a
behaviour change. The rows `P581`, `P583`, `P585`, `P586`, `P592`, `P593`, `P595` and `T73` leave the
allowlist.

- `tddy-usage/api` holds the usage binding model, `UsageContext`, `ConversationRecord` and the
  `UsageAccounting` port. `tddy-daemon` injects `tddy_usage::FileUsage` into the session host.
- `tddy-usage-records` (`packages/tddy-usage/records`) holds the codecs of `usage-context.json` and
  `usage-conversations.jsonl`.
- A host with no accounting refuses, with `FAILED_PRECONDITION`, the usage stream, a `usage` model
  report and opening a coding agent the session would account.
- Suites that need the real evaluator are in tests-only wiring parts.
- `coding_agent.rs` is at 470 production lines (562 before the split, 508 before this PR): conversation
  registration is in `usage_registration.rs`, which closes its oversized-file record.

Durable reference: [usage bindings](../../../packages/tddy-usage/docs/usage-bindings.md).
