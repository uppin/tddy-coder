# 2026-12-30 — Three callers off `tddy-session-files`

**Type:** Refactor

PR #1607 (`#flat-t4` 64) takes `tddy-daemon-rpc`, `tddy-session-agents` and `tddy-session-split` off
the `tddy-session-files` implementation, without a behaviour change. The rows `P145`, `P268` and
`P333` leave the allowlist.

- `tddy-session-files/api` holds the ports `ContextSource`, `ContextDirs`, `HostDocuments` and
  `SessionFileStores` with their values, and `LaunchSessionFiles` names the two prompt lines.
- `tddy-session-lifecycle` builds the implementations (`HostContextDirs`, `HostFiles`,
  `HostSessionFiles`) over its one filesystem and injects them.
- `PrefetchedContext` and the reading of a wire manifest entry are in `tddy-session-split`, their
  only production user.
- `P305`, `tddy-session-lifecycle` to `tddy-session-files`, stays.

Durable reference:
[attachment materialization](../../../packages/tddy-session-files/docs/attachment-materialization.md).
