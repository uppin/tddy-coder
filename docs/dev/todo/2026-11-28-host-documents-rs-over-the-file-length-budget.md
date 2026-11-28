# 2026-11-28 — host-documents.rs is over the file-length budget and grew again

**Category:** Oversized file
**Source:** `#workqueue` work item files (PR #1067), found at its `/pr-wrap` file-length gate

`packages/tddy-session-files/src/host_documents.rs` measures **551 production lines** against the
500-line budget (`/analyze-clean-code` "File length"; counted to the first `#[cfg(test)]`). It was
already over — 541 at `origin/master` — and PR #1067 grew it by **10 lines**: the
`WORK_QUEUE_FILE` scope's two arms in `validate_relative_path` and `resolve_scope_root`, which name
the work-item-files root beside the five scopes already resolved there.

**Deferred by developer instruction** (operator, 2026-11-28, at the gate): record and proceed; the
decomposition is its own follow-up. The match arm is the same shape as its five siblings, so the
natural split is per-scope-family — extraction targets the `resolve_scope_root`/`validate_relative_path`
pair rather than the containment gates, which are the crate's advertised single spellings.

## What would close it

Bring `host_documents.rs` under the 500-production-line budget by decomposition (the
`code-restructuring` skill; `extract_module` over the scope-specific arms), keeping the one-spelling
contract — `contained_in_scope_root` and `validate_relative_path` stay the only exported gates.
