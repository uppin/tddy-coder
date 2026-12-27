# 2026-12-26 — A server that exits fails its requests

**Type:** Fix

- A request pending when a language server goes away, and every later one, is refused with
  `LspError::ServerExited`, which carries how it ended. `LspClient::how_it_ended` reads the same.
- `LspAllowList::rust_only` starts rust-analyzer with cache priming off (`rust_analyzer_settings`).

See [server-exit.md](../server-exit.md). Cross-package entry:
[2026-12-26-bazel-only-rust-rust-analyzer-tests.md](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-rust-analyzer-tests.md).
