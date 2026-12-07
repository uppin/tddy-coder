# 2026-12-07 — n4 `inspect`: registered app state and CSS/DOM queries over the window request path

**Type:** Feature

Node n4 (`inspect`) of the `#app-debug` streak: a granted session's agent reads the app state
dashboard stores explicitly register, and runs read-only CSS/DOM queries, in an attached window —
a browser tab or the Tddy Desktop webview, identically, because neither capability evaluates code.
Feature design of record: [App debug tools](../../ft/coder/app-debug-tools.md) (D7, T9).

## The surface (published as the draft contract, commit 2)

- `packages/tddy-service/proto/app_debug.proto`: `WindowRequest.read_state = 7`
  (`ReadState { name }` — an empty name lists the readers), `WindowRequest.query_dom = 8`
  (`QueryDom { selector, root, limit, styles }`); `AnswerRequest` gains `StateReaders { names }`,
  `StateValue { name, json, truncated }` and `DomMatches { total, elements }` with
  `DomElement { tag, id, classes, attributes, text, box, visible, styles }`. Both generated
  TypeScript surfaces (`tddy-client-web/src/gen`, `tddy-rust-typescript-tests/gen`) regenerated
  from it.
- `packages/tddy-tool-engine`: `AppDebugReadState` and `AppDebugQueryDom` in
  `app_debug_tools.rs` — names, schemas, and the family's `is_app_debug_tool` /
  `app_debug_tool_defs()`.

## The implementation

- **`tddy-react-commons/debug`** (`src/debug/stateReaders.ts`): the reader registry —
  `registerDebugStateReader(name, read)` replaces by name and returns the unregister function,
  `listDebugStateReaders()` sorted, `readDebugState(name, cap = 64 KiB)` answering an unregistered
  name as `undefined`, a throwing reader as an error value, and an over-cap result cut to the cap
  with `DEBUG_STATE_TRUNCATION_MARKER` appended (`truncated: true`).
- **`tddy-client-web`** (`src/appDebug/domQuery.ts`, `answerInspectRequests.ts`): `queryDom` runs
  the read-only selector query (limit default 20 / at most 50, optional root inside the first match,
  per element tag/id/classes/attributes — values cut to the 200-character excerpt, a password
  input's `value` redacted — text excerpt, bounding box, visibility and up to 20 named
  computed-style properties; a `data-debug-redact` subtree reports no text and no attribute values;
  an invalid selector throws `SyntaxError`), and `answerInspectRequest` answers `ReadState` from
  the reader registry and `QueryDom` from the window's document, leaving every other request for
  its own node.
- **Store opt-ins**: the session runtime registry (`tddy-session-web`, `sessions.runtime`), the
  connection providers (`tddy-client-web`'s registry class, registered at its production creation
  sites in `tddy-web` — `connections.providers`), the notification registry (`tddy-session-web`,
  `notifications.registry`) and the agent activity registry (`tddy-chat-web`, `agent.activity`) each
  expose a `debugState()` non-secret slice and register it. Connection internals, callbacks and
  message bodies are deliberately left out.
- **`tddy-daemon-rpc`** (`exec_tool/app_debug_inspect.rs`, beside `app_debug_eval.rs`): the two
  tools' `window_id` reaches the gate (condition 6), their request bodies are built with the
  argument types the schemas declare enforced rather than coerced, and the dispatch in
  `app_debug.rs` maps the three inspect answers to the tool's JSON result, audited `completed`.
  The wrong-answer refusal is now kind-relative: a log answer to an inspect tool, an inspect answer
  to a log tool, and an eval answer to either are refused and audited, never misread. The proto's
  three new answer variants required their classifier arms in `tddy-app-debug/src/eval.rs`'s
  answer-kind match.
- **Tests**: the contract's 6 acceptance and 5 unit tests, plus 5 unit tests pinning the page's
  answering glue (`answerInspectRequests.test.ts`, added in green — the glue is production code).
  The `tddy-daemon-rpc` acceptance test runs the round trip end to end through the real
  `ExecToolService`, the gate and the pump, with the attached page as a fake answering
  `ReadState`/`QueryDom` as `tddy-client-web`'s debug agent will.
