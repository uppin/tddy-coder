# 2026-12-07 — n4 `inspect`: the two inspect tools join the `AppDebug*` family

**Type:** Feature

`src/app_debug_tools.rs`: `APP_DEBUG_READ_STATE` (`AppDebugReadState`) and `APP_DEBUG_QUERY_DOM`
(`AppDebugQueryDom`) join the family's names, `is_app_debug_tool` and `app_debug_tool_defs()`
(`#app-debug` n4).

- `AppDebugReadState`: without a name, list the state readers a dashboard window registered; with
  one, read it (JSON, size-capped). Token, vault and credential stores are never readable.
- `AppDebugQueryDom`: a read-only CSS selector query — match count, and per element (up to 50) its
  tag, id, classes, attributes, a text excerpt, box, visibility and the computed-style properties
  the caller names.

Whether a call is served stays the daemon's gate, reached through `AppDebugPort`; the engine adds
nothing to either decision.

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
