# 2026-12-07 — App debug tools: a granted session reads registered app state and runs CSS/DOM queries in a dashboard window

Node n4 (`inspect`) of the `#app-debug` streak: over n2's daemon→page request path, the new
`AppDebugReadState` and `AppDebugQueryDom` tools read what an attached dashboard window explicitly
exposes — in a browser tab and in the Tddy Desktop webview alike, because neither capability
evaluates code (D7, threat T9):

- **App state is an allow-list, not object walking.** A store registers a named reader returning
  its non-secret slice (`registerDebugStateReader` in `tddy-react-commons/debug`); nothing is
  reachable by reachability, and token, vault and credential stores never register. A second
  registration of a name replaces the first; the unregister function removes it.
- **`AppDebugReadState`** without a name lists the registered readers, sorted; with a name it reads
  one: the slice as JSON, capped at 64 KiB — a longer result is cut and ends with a truncation
  marker, so the agent sees the cap rather than a silent omission. A reader that throws answers an
  error value, so one broken store does not fail the tool.
- **The first readers** are non-secret slices of the dashboard's own stores: the session runtime
  registry (which sessions are mounted, which is focused, byte counters), the connection providers
  (the registered wires, in precedence order), the notification registry (each session's activity,
  attention and seen moments) and the agent activity registry (counts and transcript cursors —
  never message bodies).
- **`AppDebugQueryDom`** runs a read-only CSS selector query, optionally inside the first element
  another selector matches. It answers the total match count and, per element up to the limit
  (default 20, at most 50): tag, id, classes, attributes (values cut to 200 characters; a password
  input's `value` redacted), a text excerpt (≤ 200 characters), the bounding box, visibility, and
  up to 20 computed-style properties the caller names. A `data-debug-redact` subtree reports no
  text and no attribute values, an invalid selector is refused (`SyntaxError`), and nothing in the
  page changes.
- **Every call is gated and audited** as every other app debug tool's is: the daemon's gate decides
  once per call, the question travels the window's attach stream through the request pump (10 s
  deadline, bounded queue, per-session rate), and the outcome is recorded under the call's
  `audit_id`. An answer of the wrong kind is refused and audited, never misread.
