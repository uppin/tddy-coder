# 2026-12-31 — The index daemon behind an interface, its extensions handed in

**Type:** Refactor

PR #1632 (`#flat-t4` 42) takes `tddy-daemon-rpc`, `tddy-lsp-executor` and `tddy-tools` off the index
daemon's implementation, and the index daemon off `tddy-zed-extensions`, without a behaviour change.
The rows `P125`, `P139`, `P201`, `P207` and `P375` leave the allowlist.

- `tddy-index-daemon-interface`, new, holds the `code_index` protocol and the `IndexedWorkspaces` port.
- `tddy-code-restructuring/api` holds the `PlanListing` port the plan dialog reads through.
- `VerifiedLanguages` stands beside `SourceVerify` in the engine; `tddy-zed-extensions` implements it
  and builds the host's language registry. The programs hand both in.
- Four index daemon suites that use real extensions live in its `whole/wiring-tests`.

Durable reference: [the code index service](../../../packages/tddy-index-daemon/docs/code-index-service.md).
