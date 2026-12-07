# 2026-12-07 — n4 `inspect`: the agent activity registry exposes its non-secret slice to the app debug tools

**Type:** Feature

`src/agentActivityRegistry.ts` gains `debugState()`: each session's counts and cursors only —
`count`, `countLoaded`, `oldestSeq`, `atOldest`, `seenCount`, `snapshotLoaded`, `notRecorded`. The
message bodies are deliberately left out: conversation text is not a non-secret slice.

The app-lifetime singleton registers it as a debug state reader named `agent.activity`
(`registerDebugStateReader` from `tddy-react-commons/debug`), so a granted session's
`AppDebugReadState` can read it (`#app-debug` n4).

Cross-package entry: [2026-12-07-app-debug-inspect-node-four](../../../docs/dev/changesets/2026-12-07-app-debug-inspect-node-four.md).
