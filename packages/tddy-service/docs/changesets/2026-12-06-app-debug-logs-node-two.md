# 2026-12-06 — n2 `logs`: `WindowRequest` frames and the `AnswerRequest` RPC

**Type:** Feature

`proto/app_debug.proto` gains the daemon→page request path (`#app-debug` n2):

- `AppDebugFrame.request` — a `WindowRequest` (`request_id` plus one of `ReadLogs { cursor, limit
  }`, `GetLogLevel`, `SetLogLevel { mask | reset }`), pushed to an attached window over its attach
  stream.
- `AnswerRequest` — the page's answer RPC, carrying `LogLines { lines, next_cursor }`, `LogLevel {
  mask, namespaces_seen }` or an `error` string; a single-use answer matched by request id and
  window.

Both generated TypeScript surfaces (`tddy-client-web/src/gen`, `tddy-rust-typescript-tests/gen`)
regenerated from it.
