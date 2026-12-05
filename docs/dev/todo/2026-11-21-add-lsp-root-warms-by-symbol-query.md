# 2026-11-21 — `AddLspRoot` warms a root with an empty symbol query instead of `code_index.Warm`

**Category:** Technical debt (left by `#orchestra` 8/9, #986)
**Source:** `packages/tddy-daemon-rpc/src/exec_tool/lsp_roots.rs` (`warm`)
**Consent:** the developer chose to defer this on 2026-11-22 at the `#orchestra` stack's TODO gate.

`AddLspRoot` starts loading an added root's index by sending an empty `LspSymbols` query through the
registered `LspExecutor` (`tddy_core::toolcall::lsp::lsp_executor()`), on a blocking task, and ignores
the answer. It is best effort: the trait has no warm call, and an empty query is the cheapest one that
makes the index daemon load the root. A host with no executor, or one that does not serve the root,
loads it on the first real query.

The real warm path exists: the index daemon's `code_index.Warm` RPC, which the Code pane's
`code_session` dials through `tddy_daemon_rpc::code_navigation::connect_index` (no session start warms
any more: the index loads on first use, `2026-12-05-lazy-code-index`). It is not reachable from
`ExecToolRpcHandler`: the handler holds no `IndexChannelSource`; `code_session` and the navigation
service are given one in `tddy-daemon`'s wiring.

**Why deferred:** reaching `Warm` means threading the daemon's `IndexChannelSource` (and its
`SupportRegistry`) into `ExecToolRpcHandler` from `tddy-daemon`'s wiring — a host-construction change in
a package `#orchestra` 8/9 does not otherwise touch — or adding a `warm` method to the `LspExecutor`
trait in `tddy-core` and its every implementation.

**What would close it:** give `ExecToolRpcHandler` an optional `Arc<dyn IndexChannelSource>` (plus the
supports registry) from `tddy-daemon`'s wiring, and have `lsp_roots::warm` dial `Warm` for the added
root through `code_navigation::connect_index` and drain it, as `code_session` does — `AddLspRoot` is a
first use; drop the symbol query and
its `TODO(docs/dev/todo/2026-11-21-add-lsp-root-warms-by-symbol-query.md)` marker.
