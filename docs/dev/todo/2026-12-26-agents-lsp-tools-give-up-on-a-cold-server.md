# 2026-12-26 — The agents' LSP tools give up before a cold rust-analyzer can answer

**Category:** Behaviour gap
**Source:** `#bazel-only-rust` 4/16 (PR #1404)

## The gap

Where the daemon has no `index_daemon:` section, and in `tddy-sandbox-app`, an agent's `Lsp*` tools ask a
rust-analyzer of their own (`tddy-lsp-executor`). Each request is given the client's default **10 s**
(`DEFAULT_REQUEST_TIMEOUT` in `packages/tddy-lsp/src/client.rs`), and a server left unused for **5 minutes** is
stopped (`register_code_intelligence` in `packages/tddy-daemon/src/runtime/mount_host.rs`, and the sandbox app's
`main.rs`). A server that has just started cannot answer a reference search on a large workspace inside 10 s.

Measured on this repository (2760 crates in the project, a developer host at load 13-22, 2026-12-26), from starting
the server:

| | cache priming on | cache priming off (as started now) |
|---|---|---|
| graph loaded | 45-53 s | 4-6 s |
| first find-references | 38-42 s | 114-115 s |
| first rename | 0.5-1.5 s | 5 s |
| second find-references | 2-3 s | 26-27 s |

So the first `LspReferences` of a session times out either way. `restructure` is not affected: its requests are bounded
by 600 s, which a one-shot run that never warms spends about two minutes of on its first reference search.

The index daemon stops an unused server after 10 minutes, and its `Warm` searches the workspace's symbols before it
says ready (about 40 s here), after which the first find-references takes about 47 s and the next about 2 s.

## Choices

- **Warm on session start**: ask for the symbols once when the session's server is started, so the cost is paid before
  the agent's first question.
- **A longer limit with progress**: give the request the time a cold server needs, and tell the agent what the server
  is doing meanwhile.
- **A longer idle time than 10 minutes** (5 for the executor): pay the cold start less often. rust-analyzer holds
  several gigabytes while it is kept.
