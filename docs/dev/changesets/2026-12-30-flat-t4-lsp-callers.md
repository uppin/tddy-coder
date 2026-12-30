# 2026-12-30 — Zed extensions reach language servers through the lsp api

**Type:** Refactor

PR #1584 (`#flat-t4` 19) cuts the allowlist row `P411` (`tddy-zed-extensions` → `tddy-lsp`) without a
behaviour change.

- `tddy-lsp/api` gains `DocumentDiagnostics` (`handshake`, `sync_document`, `pull_diagnostics`,
  `did_close`), implemented by `LspClient`.
- `ExtensionVerify` takes `Arc<dyn DocumentDiagnostics>`; the index daemon hands its clients over as
  that port. `tddy-zed-extensions` depends on `//packages/tddy-lsp/api` alone.
- The suites that start a real language server, and the outline suite that shares their support
  modules, run in `tddy-zed-extensions/whole/wiring-tests`. `testkit::the_fixtures` is public so they
  find the fixtures.

## Decisions

- `P67` (`tddy-code-restructuring` → `tddy-lsp`) is not cut and its row is restored unchanged. The
  plan expected `LspServers` / `LspQueries` to suffice; they do not. The engine holds `Arc<LspClient>`
  throughout (abandonable requests, `execute_command`, document sync, notifications, server status,
  root re-description), `restructure_cli` builds the `LspRegistry` itself, and more than twenty live
  rust-analyzer suites use the real registry. Cutting it needs a full client port, a registry injected
  through `tddy-tools`, and those suites moved: a change of its own.
- `P199` (`tddy-index-daemon` → `tddy-lsp`) is not cut and its row is restored unchanged: the daemon
  passes its `Arc<LspClient>` into the engine's public API, so it follows `P67`.

Durable reference: [`interface.md`](../../../packages/tddy-lsp/docs/interface.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
