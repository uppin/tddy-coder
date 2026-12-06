# 2026-12-06 — App debug tools — n2 `logs`: the request path, page log capture and the log mask

**Type:** Feature

Node n2 of the `#app-debug` streak (#1161, on n1's #1160) opens the only path by which the daemon
asks an attached window something and waits for its answer, and ships the first traffic over it: a
granted session's agent tails the window's captured DEBUG logs and reads or sets its `debug` mask.
Feature doc: [app-debug-tools.md](../../ft/coder/app-debug-tools.md).

## What this node delivers

- **`tddy-app-debug`**: `RequestPump` (`src/pump.rs`) — the daemon→page request path. A window is
  open on the pump from the moment its attach stream is handed back; `send` admits a request
  (window open, the session under its rate, the window's queue under its bound), mints a unique
  `request_id`, pushes the `Request` frame through the window's sink and waits for the matching
  answer up to `PumpLimits::deadline` (10 s), auditing `timed_out` — and every other refusal it
  produces itself, exactly once — under the call's `audit_id`. `answer` accepts an answer once and
  only from the window the request went to; `close` — wired to the page's stream ending or the
  tools going off — fails the window's pending requests at once. Bounds: 16 pending per window,
  10 requests per session per second (sliding one-second window).
  [architecture.md](../../packages/tddy-app-debug/docs/architecture.md).
- **`tddy-service`**: `app_debug.proto` gains `AppDebugFrame.request` (`WindowRequest`: `ReadLogs`,
  `GetLogLevel`, `SetLogLevel`) and the `AnswerRequest` RPC (`LogLines`, `LogLevel` or `error`);
  both generated `*_pb.ts` files regenerated.
- **`tddy-daemon-rpc`**: the app-debug arm dispatches the three log tools through the pump — the
  tools carry their `window_id` into the gate (condition 6 weighs it), a malformed call
  (unparsable JSON, missing or empty `window_id`, a `SetLogLevel` with neither a string `mask` nor
  `reset: true`, or a mask naming a namespace outside `tddy:*`) is refused `invalid_argument`
  ahead of the port, and an admitted call's answer becomes the tool's JSON result. `stream_execute_tool`
  gains no lines.
- **`tddy-tool-engine`**: `AppDebugReadLogs`, `AppDebugGetLogLevel`, `AppDebugSetLogLevel` names
  and schemas.
- **`tddy-client-web`**: `logCapture.ts` (`createLogCapture` — every `debug`-namespace line and
  `console.*` call captured while attached into a 2,000-line ring buffer with a monotonic cursor;
  `redactSecrets` replacing daemon tokens (`v2.…`) and `Bearer …` values before a line is stored),
  `maskControl.ts` (`createMaskControl` — the running `debug` mask, `tddy:*` only, window-scoped
  and never persisted), `answerLogRequests.ts` (`answerLogRequest` — the three log requests
  answered from the capture and the mask, anything else left for its own node) and the optional
  `answer` hook on `attachThisWindow`.

## Operator decisions at green (2026-12-06)

- The pump audits every refusal it produces itself (deadline → `timed_out`, rate/bounds/not-found →
  `refused`), so an outcome is never audited twice and the caller of `send` writes no record.
- Agent-supplied tool arguments are parsed strictly at the daemon: a wrong-typed `cursor`/`limit`
  or a `SetLogLevel` naming neither `mask` nor `reset` is `invalid_argument`, never coerced.
- The empty mask is valid on both sides (it switches every namespace off until reload).

## Deferred restructuring

Deferred under the operator's standing instruction for this node: **no restructuring, no file
splits — record deferrals instead.**

- The function extractions `/analyze-clean-code` flagged in the new code (`RequestPump::send`,
  `RequestPump::dispatch`, `ServedAppDebug::ask_the_window`, `createLogCapture`) and the
  pre-existing ones it re-flagged (`attach_window`, `set_session_grant`, `apply_settings` and the
  per-RPC preamble they share):
  [2026-12-06-app-debug-n2-function-extractions-deferred.md](../todo/2026-12-06-app-debug-n2-function-extractions-deferred.md).
- The page-answer size bound `/validate-prod-ready` raised (the daemon validates who answers, not
  the answer's size; the threat model covers the log path):
  [2026-12-06-app-debug-n2-page-answer-size-bound.md](../todo/2026-12-06-app-debug-n2-page-answer-size-bound.md).
- The only file over the 500-line budget in the diff is **generated** output
  (`tddy-rust-typescript-tests/gen/app_debug_pb.ts`, 423 → 720 lines) — the drift gate regenerates
  it and it is never split.

## Scoped verification (touched packages only; whole-workspace health is CI's)

- `./test -p tddy-app-debug` — 36 pass / 0 fail (17 unit, 4 audit, 9 gate, 3 request-pump
  acceptance, 3 window-routing).
- `./dev cargo test -p tddy-tool-engine` — 0 failed.
- `cargo check -p tddy-daemon-rpc`, `cargo check -p tddy-daemon` — clean, no warnings; their tests
  run on CI by operator instruction.
- `bun test src/appDebug` (`tddy-client-web`) — 15 pass / 0 fail; `tsc --noEmit` clean.
- `cargo clippy -p tddy-app-debug`, `-p tddy-daemon-rpc` (`-- -D warnings`) — clean; `cargo fmt`
  applied.
- `/validate-tests`: 24 tests reviewed against fluent-tests; 0 critical, the two warnings fixed in
  this node (bounded waits, audit assertions per the Testing Plan).
- `/validate-prod-ready`: 11 production files checked, 0 blockers; the warnings fixed or recorded
  as the two deferrals above.
- The Rust CRAP/coverage pass (`/analyze-code-issues`) was started for `tddy-app-debug` and
  **aborted for disk**: the instrumented build filled the machine's root filesystem and the shared
  `/mnt/data` dropped toward the operator's 25 G floor; `./clean` recovered 50 G and the pass was
  not retried. No CRAP record was written; the LLM quality pass
  (`/analyze-clean-code`) covered the same code and its findings are the deferral above.
