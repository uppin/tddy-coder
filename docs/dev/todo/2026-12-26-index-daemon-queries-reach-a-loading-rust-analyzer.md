# 2026-12-26 — Code-intelligence queries reach a rust-analyzer that is still loading

**Category:** Upstream defect (worked around in the restructure engine only)
**Source:** `#bazel-only-rust` 4/16 (PR #1404), `extract_method_guard_lift_acceptance` under Bazel
**Planned:** its own PR after #1404 lands (orchestrator, 2026-12-26)

## The defect

rust-analyzer 1.94.1 cancels what is in flight when a load ends: it finishes priming its caches and frees memory
(`AnalysisHost::trigger_garbage_collection` → salsa's `trigger_lru_eviction`), which cancels every running query
**without starting a new revision**. A query cancelled inside a salsa cycle leaves the cycle's head with no value,
and salsa 0.25.2 (`function/execute.rs`) answers every later fetch of it in that revision by throwing:

    WARN handle_code_action: Propagating panic for cycle head that panicked in an earlier execution in that revision

The client sees `ContentModified` (-32801), at once, every time.

**How long it lasts:** until the server's revision changes, that is, until the next change to any file it tracks (an
edit on disk, or a `didChange` with new text). The next edit clears it: salsa re-executes a memo from an earlier
revision. With no edit, it lasts until the server exits. (Read from the two sources; the clearing was not reproduced.)
Only requests needing the poisoned query fail: in the recorded run hover still answered while every code action was
refused.

**Seen:** a `textDocument/hover` sent during the load was cancelled at the end of priming, and the next 30
`textDocument/codeAction` requests, over 6 s, were all refused. One run in forty of one test.

No upstream report of this sequence was found. [rust-lang/rust-analyzer issue 23347](https://github.com/rust-lang/rust-analyzer/issues/23347)
shows the same warning after a real panic. Nothing has been posted: that is the operator's call.

## Call sites that still query a loading server

The restructure engine is covered (`REQUESTS_THAT_NEED_TYPES` in
`packages/tddy-code-restructuring/src/backends/rust/readiness.rs`). These send their request as it arrives, to the
same warm server the engine uses:

| Caller | Where | Requests |
|---|---|---|
| `tddy-index-daemon`, serving `code_index` (the dashboard's code navigation, through `tddy-daemon-rpc`) | `navigation.rs` `locations_at` | `textDocument/definition`, `textDocument/references` |
| | `navigation.rs` `hover_at` | `textDocument/hover` |
| | `symbols.rs` `symbols_of` | `workspace/symbol`, `textDocument/documentSymbol` |
| | `symbols.rs` `diagnostics_of` | diagnostics |
| `tddy-lsp-executor` (the agents' LSP tools) | `lib.rs` `definition`, `references`, `hover` | the same three |
| | `lib.rs` `symbols` | `workspace/symbol`, `textDocument/documentSymbol` |
| | `lib.rs` `diagnostics`, `workspace_diagnostics` | diagnostics, `workspace/diagnostic` |

`documentSymbol` is read from the syntax tree and computes no type. Whether `workspace/symbol` can be caught in a
cycle was not checked. None of this was reproduced through these callers.

## What a user sees once a server is poisoned

- From the index daemon: the RPC fails as `internal`, `lsp server error -32801: content modified` (`status_of_lsp`).
- From an agent's LSP tool: the tool's error is `lsp server error -32801: content modified`.
- Nothing says the server is the problem or that an edit would clear it, and asking again gets the same answer.
- On a shared warm server, one caller's query can poison it for the others, a restructure run included.

## Recommendation

Hold a type query while the server says it is loading, within the request's own time limit (the client's default is
10 s), and if the server is still loading then, answer with an error that says **still loading** rather than forwarding
the query. The status is already kept on the shared client (`LspClient::server_status`), so one gate in `tddy-lsp`'s
query methods covers every caller in the table. A server that never reports its loading is queried as now.

`fake_lsp --poisons-a-query-asked-while-loading` drives the case.

## Also not covered

A file another program edits while the engine has a request in flight can start a load the engine has not heard of
yet; the server cancels that request when it applies the edit, and the re-send waits.
