# 2026-12-30 — Seven more callers off `tddy-core`

**Type:** Refactor

PR #1590 (`#flat-t4` 25) cuts the allowlist rows `P50` (`tddy-bsp`), `P112` (`tddy-daemon-livekit`),
`P155` (`tddy-daemon-sandbox`), `P189` (`tddy-host-service`), `P198` (`tddy-index-daemon`), `P206`
(`tddy-lsp-executor`) and `P230` (`tddy-sandbox-runner`), each an edge to `tddy-core`, without a
behaviour change.

- `tddy-session-worktree/head` is a library that reads a worktree's HEAD through the `Fs` port.
  `tddy_session_worktree::git_head` re-exports it.
- `tddy-toolcall/api` holds the relay's `LspExecutor`, `RestructureExecutor`,
  `ConversationSpawnHandler` and `GithubCredentialHandler` ports, the host-service method names and
  the conversation wire formats. The process slots of the two executors stay in `tddy-toolcall`.
- The daemon and the sandbox app build their `TddyLspExecutor` and register it;
  `tddy_lsp_executor::register` does not exist.
- `BspServiceDeps` takes an `ActionSummaryLister`; `build_cli` takes a `ToolcallRelay` port;
  `DaemonBspService::new` and `build_bsp_service_entry` take a `DaemonBspDeps`.
- `tddy-sandbox-runner` takes its stderr redirect through `install_stderr_redirect`, installed by the
  program; `--stdio` fails when a redirect is needed and none is installed.

The rows `P4`, `P59`, `P220`, `P242` and `P385` stand:
[remaining core callers](../todo/2026-12-30-flat-t4-core3-remaining-core-callers.md).
