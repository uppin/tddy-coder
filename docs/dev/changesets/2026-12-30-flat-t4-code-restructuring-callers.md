# 2026-12-30 — The LSP executor's tests leave the restructure engine

**Type:** Refactor

PR #1585 (`#flat-t4` 20) cuts the allowlist row `T21` (`tddy-lsp-executor` →
`tddy-code-restructuring`, test-only) without a behaviour change. The one suite that stands in an
installed extension's `LanguageSupport` runs in `tddy-lsp-executor/whole/wiring-tests`
(`index_availability_acceptance`).

## Decisions

`P197` (`tddy-index-daemon`), `P410` (`tddy-zed-extensions`) and `P372` (`tddy-tools`) →
`tddy-code-restructuring` are not cut and their rows are restored unchanged. The plan routed them
through the `CodeAnalysis` port, which covers coverage, reports, duplicates and complexity; none of
these callers uses that. The index daemon hosts the engine (runner, plan store, console), the Zed
extensions implement its `LanguageSupport` / `SourceVerify` and build its `ServerBackend`, and
`tddy-tools` runs `restructure_cli` and its console rendering. Each needs an interface of the engine
itself, which does not exist: a much larger change.

Durable reference: [`flat-dependencies.md`](../guides/flat-dependencies.md).
