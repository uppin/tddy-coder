# 2026-12-07 — n4 `inspect`: read-only DOM queries and the page's inspect answering

**Type:** Feature

`src/appDebug/domQuery.ts`: `queryDom(document, query)` runs a read-only CSS selector query —
optionally inside the first element a root selector matches — answering the total match count and,
per element up to the limit (default 20, at most 50), its tag, id, classes, attributes (values cut
to the 200-character excerpt; a password input's `value` redacted), a text excerpt, bounding box,
visibility, and up to 20 computed-style properties the caller names. A `data-debug-redact`
subtree reports no text and no attribute values; an invalid selector throws `SyntaxError`;
nothing in the page changes.

`src/appDebug/answerInspectRequests.ts`: `answerInspectRequest` answers `ReadState` from the app
state readers (`tddy-react-commons/debug`'s registry — an empty name lists the readers sorted, a
name reads one capped at 64 KiB, an unregistered name answers an error) and `QueryDom` from the
window's document, leaving every other request for its own node. Same page code serves a browser
tab and the Tddy Desktop webview — neither capability evaluates code (`#app-debug` n4).

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
