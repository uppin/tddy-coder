# App debug tools — n4: app state and CSS/DOM queries — PRD

**Date**: 2026-12-06
**PRD Type**: Enhancement (slice of a new capability)
**Streak**: `#app-debug` — n4 of 5. The feature design of record (gate, threat model, capability
matrix, decisions D1–D10) is n1's PRD on `plan/app-debug-tools` (#1160).

## Affected Features

- **Primary**: [Managed codebase subagents / session tools](../managed-codebase-subagents.md):
  `AppDebugReadState`, `AppDebugQueryDom`.

## Summary

A granted session can read the app state the dashboard explicitly exposes, and can run read-only
CSS/DOM queries in an attached window. This works in a browser tab and in the Tddy Desktop webview.

## Proposed Changes

| Tool | What it does |
|---|---|
| `AppDebugReadState` | List the registered state readers, or read one (JSON, size-capped). Only readers the app registers explicitly; never token, vault or credential stores |
| `AppDebugQueryDom` | Read-only CSS selector query (optional root). Returns the match count, then per element up to the limit: tag, id, classes, attributes, text excerpt, bounding box, visibility, and up to 20 computed-style properties the caller names. Password inputs' values and `data-debug-redact` subtrees are redacted |

The first readers are non-secret slices of the session runtime registry, the connection providers,
the notification registry and the agent activity registry.

### What's staying the same

Nothing here evaluates code or changes the page. The gate and the audit are n1's.

## Acceptance Criteria

- [ ] `AppDebugReadState` lists and reads only registered readers. An oversized result is truncated
      with a marker.
- [ ] `AppDebugQueryDom` returns matched elements with the requested computed styles, capped at the
      limit, with the total match count.
- [ ] A password input's value and a `data-debug-redact` subtree are redacted.
- [ ] Both tools work in the desktop webview as well as in a browser tab.

## References

- n1 `windows` (#1160): gate and audit. n2 `logs`: the request path.
