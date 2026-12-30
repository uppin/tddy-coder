# The interface of `tddy-lsp`

`tddy_lsp_api::api` (built from `api/`, re-exported as `tddy_lsp::api`) is what a caller depends on
when it needs a language server's answers but not the registry or the JSON-RPC client.

It holds the values (`LanguageId`, `LaunchSpec`, `LspAllowList`, `RootSettings`, `Position`, `Range`,
`Location`, `Diagnostic`, `SymbolInfo`, `LspKey`, `DocumentSource`), `LspError`,
[workspace-root resolution](workspace-root.md) over the filesystem port, and three ports:

| Port | What it is | Implemented by |
|---|---|---|
| `LspServers` | The running servers, one per `(workspace root, language)`: `get_or_spawn`, `bind_target` | `LspRegistry` |
| `LspQueries` | What a running server answers: diagnostics, definition, references, hover, symbols | `LspClient` |
| `DocumentDiagnostics` | Announcing a document's text and pulling its diagnostics: `handshake`, `sync_document`, `pull_diagnostics`, `did_close` | `LspClient` |

The program's wiring builds the `LspRegistry`, injects it as `Arc<dyn LspServers>` and drives its idle
reaper: `tddy-daemon` and `tddy-sandbox-app` do so for `tddy-lsp-executor`, which names neither the
registry nor the client.
