# 2026-12-28 — An `:api` for `tddy-lsp`, `tddy-code-analysis` and `tddy-lsp-executor`

**Type:** Refactor

PR #1545 (`#flat-t4` 6) cuts the allowlist rows `P196` (`tddy-index-daemon` → `tddy-code-analysis`),
`P208` (`tddy-lsp-executor` → `tddy-lsp`) and `P376` (`tddy-tools` → `tddy-lsp-executor`) without a
behaviour change.

- `tddy-lsp/api` holds the LSP values, errors, workspace-root resolution and the `LspServers` /
  `LspQueries` ports. `tddy-lsp-executor::register` and `TddyLspExecutor::with_fs` take the servers;
  `tddy-daemon` and `tddy-sandbox-app` build the `LspRegistry` and reap it.
- `tddy-code-analysis/api` holds the analysis values, errors and the `CodeAnalysis` port, implemented by
  `WarmCodeAnalysis`. `CodeIndexPorts` requires it.
- `tddy-lsp-executor/api` holds the `Lsp*` tool catalog.
- The tests that need the real implementations moved to `tddy-lsp-executor/whole/wiring-tests` and
  `tddy-index-daemon/whole/wiring-tests`.
- `P67`, `P197`, `P199`, `P372`, `P410`, `P411` and `T21` stay: they need the restructure engine behind a
  language-client port and its own interface.
- Code issues: `tddy-index-daemon` `oversized-file-index` closed (`src/index.rs` **439** production lines,
  budget 500). `tddy-daemon` `mount_host.rs` 580 → 584 and `tddy-sandbox-app` `main.rs` 1,027 → 1,031
  (registry wiring), both stay open.

Durable reference: [`packages/tddy-lsp/docs/interface.md`](../../packages/tddy-lsp/docs/interface.md).
