# 2026-12-26 — Code-intelligence queries reach a rust-analyzer that is still loading

**Category:** Behaviour gap
**Source:** `#bazel-only-rust` 4/16 (PR #1404)
**Planned:** its own PR after #1404 lands (orchestrator, 2026-12-26)

## The gap

The restructure engine asks a loading server nothing that needs types (`REQUESTS_THAT_NEED_TYPES` in
`packages/tddy-code-restructuring/src/backends/rust/readiness.rs`). The other callers of the same warm server send
their request as it arrives, and a loading server answers from what it has read so far:

| Caller | Where | Requests |
|---|---|---|
| `tddy-index-daemon`, serving `code_index` (the dashboard's code navigation, through `tddy-daemon-rpc`) | `navigation.rs` `locations_at` | `textDocument/definition`, `textDocument/references` |
| | `navigation.rs` `hover_at` | `textDocument/hover` |
| | `symbols.rs` `symbols_of` | `workspace/symbol`, `textDocument/documentSymbol` |
| | `symbols.rs` `diagnostics_of` | diagnostics |
| `tddy-lsp-executor` (the agents' LSP tools) | `lib.rs` `definition`, `references`, `hover` | the same three |
| | `lib.rs` `symbols` | `workspace/symbol`, `textDocument/documentSymbol` |
| | `lib.rs` `diagnostics`, `workspace_diagnostics` | diagnostics, `workspace/diagnostic` |

## What a user sees

An empty or partial answer: no definition, or fewer references than there are. The index daemon sends the server's
index state with the answer; an agent's LSP tool says nothing, so the agent reads "no references" as a fact. This is
read from the protocol, not reproduced through these callers.

It lasts until the server has loaded; asking again then gets the whole answer. A query no longer leaves the server
unable to answer: that needed cache priming, which is off
([why](2026-12-26-rust-analyzer-priming-end-poisons-a-cycle.md)).

## Recommendation

Hold a type query while the server says it is loading, within the request's own time limit (the client's default is
10 s), and if the server is still loading then, answer with an error that says **still loading** rather than forwarding
the query. The status is already kept on the shared client (`LspClient::server_status`), so one gate in `tddy-lsp`'s
query methods covers every caller in the table. A server that never reports its loading is queried as now.
`LspAllowList::rust_only` advertises no `experimental.serverStatusNotification`, so the servers it starts report
nothing until it does.

## Also not covered

A file another program edits while the engine has a request in flight can start a load the engine has not heard of
yet; the server cancels that request when it applies the edit, and the re-send waits.
