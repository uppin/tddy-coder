# 2026-12-30 — Test suites that join two deep modules live in tests-only parts

**Type:** Refactor

PR #1616 (`#flat-t4` 38) takes the implementations of `tddy-daemon-livekit`, `tddy-lsp`,
`tddy-host-roster`, `tddy-livekit` and `tddy-session-tool-client` out of the tests of
`tddy-daemon-rpc` and `tddy-session-lifecycle`, without a behaviour change. The rows `T9`, `T11`,
`T31`, `T32`, `T33` and `T35` leave the allowlist.

- 17 suites of `tddy-daemon-rpc` are in `tddy-daemon-rpc/whole/wiring-tests`, and 7 of
  `tddy-session-lifecycle` in the new `tddy-session-lifecycle/whole/wiring-tests`. Their acceptance-list
  labels and their `livekit` and `host-tools` tags move with them, and the fixtures they share with the
  staying suites are named with `#[path]`.
- The remaining uses in `tddy-daemon-rpc` name `tddy-daemon-kernel/api` and `tddy-lsp/api`.

Durable reference: the READMEs of
[the daemon RPC part](../../../packages/tddy-daemon-rpc/whole/wiring-tests/README.md) and
[the lifecycle part](../../../packages/tddy-session-lifecycle/whole/wiring-tests/README.md).
