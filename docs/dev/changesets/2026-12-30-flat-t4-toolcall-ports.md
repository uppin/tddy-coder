# 2026-12-30 — GitHub client and tool engine off `tddy-core`

**Type:** Refactor

PR #1595 (`#flat-t4` 58) takes `tddy-github` and `tddy-tool-engine` off the `tddy-core` facade,
without a behaviour change. The rows `P177` and `P365` leave the allowlist.

- The tool engine holds its own slots for the LSP and restructure executors
  (`register_lsp_executor`, `register_restructure_executor`), typed by the ports of `tddy-toolcall`'s
  interface. `tddy-daemon` and `tddy-sandbox-app` register one `Arc` with the relay and with the engine.
  An api holds no process registry, so the relay's slots stay in `tddy-toolcall`.
- The session display-name rule is in `tddy-changeset/format`; the containment rule for a remote
  worktree is private to the tool engine.
- `tddy-github` no longer knows the session's toolcall socket: `RealGithubPrApi::asking` is the
  injection point, and the suite over a real socket is one of the crate's wiring tests.

Durable reference: [`tddy-tool-engine` README](../../../packages/tddy-tool-engine/README.md),
[REST token](../../../packages/tddy-github/docs/rest-token.md).
