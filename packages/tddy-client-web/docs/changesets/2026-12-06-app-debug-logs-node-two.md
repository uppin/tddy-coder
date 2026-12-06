# 2026-12-06 — n2 `logs`: the page captures its logs, holds its mask and answers the daemon's requests

**Type:** Feature

The page-side half of the app-debug request path (`#app-debug` n2), in `src/appDebug/`:

- `logCapture.ts` — `createLogCapture` hooks the page's `console.debug/log/info/warn/error` and
  its `debug` log function while the window is attached with the tools effectively on: every line
  is stamped (monotonic `seq`, clock time, level, namespace — `console` for console calls, the
  namespace token for a `debug` line), redacted by `redactSecrets` (daemon tokens `v2.…` and
  `Bearer …` values become `<redacted>`) **before it is stored**, and held in a 2,000-line ring
  buffer that keeps the newest lines; `read(cursor, limit)` pages from a cursor and answers the
  next cursor; `namespacesSeen()` lists the sorted `debug` namespaces seen; `stop()` restores the
  hooked functions and clears the buffer.
- `maskControl.ts` — `createMaskControl` holds the window's running `debug` mask: it starts at the
  configured mask, `set` accepts `tddy:*` namespaces only (a foreign namespace throws
  `ForeignNamespaceError` and changes nothing) and applies through the injected `apply` — it
  never touches `localStorage`, so a reload restores the configured mask — and `reset` restores
  it at once. The empty mask is valid.
- `answerLogRequests.ts` — `answerLogRequest` answers the daemon's `ReadLogs` (limit 0 means the
  200-line default page), `GetLogLevel` and `SetLogLevel` requests from the capture and the mask,
  answering a foreign mask with an error, and returns `undefined` for a request this module does
  not own (later nodes answer their own).
- `attach.ts` — `attachThisWindow` takes an optional `answer` hook: a `Request` frame on the
  attach stream is answered through it and sent back with `AnswerRequest` under its request id
  and window id; a throwing hook answers an error, and a refused answer (lost to the daemon's
  timeout, window gone) never tears the attach stream down.
