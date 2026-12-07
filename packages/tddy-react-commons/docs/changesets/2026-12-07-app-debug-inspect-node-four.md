# 2026-12-07 — n4 `inspect`: the debug state reader registry

**Type:** Feature

`src/debug/stateReaders.ts` (exported as `tddy-react-commons/debug`): the named reader registry the
app debug tools read app state through (`#app-debug` n4, threat T9). A store registers a reader
returning its non-secret slice; nothing is reachable by walking objects.

- `registerDebugStateReader(name, read)` returns the unregister function; a second registration of
  a name replaces the first.
- `listDebugStateReaders()` answers the registered names, sorted.
- `readDebugState(name, cap = DEBUG_STATE_CAP)` answers `undefined` for an unregistered name, a
  throwing reader as an error value, and otherwise the slice as JSON cut to `cap` characters with
  `DEBUG_STATE_TRUNCATION_MARKER` appended (`truncated: true`) — the reader sees the cap rather
  than a silent omission.

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
