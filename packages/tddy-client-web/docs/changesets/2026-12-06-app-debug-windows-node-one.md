# 2026-12-06 — App debug tools — n1 `windows`

**Type:** Feature

`src/appDebug/attach.ts` — `attachThisWindow` attaches this dashboard window to its own daemon over
its own transport (HTTP in a browser, the IPC bridge in Tddy Desktop) with the operator's token,
consumes the attach stream's `Availability` frames and reports every change through `onChange`,
starting at `detached`; a refused attach (no eligible project, tools off) or a dropped stream
leaves the window detached, and nothing is retried until the next call. `AttachedWindowHandle.detach()`
ends the stream. A window shows a banner while the daemon reports the tools effectively on; capture,
mask, state, DOM and eval join in later `#app-debug` nodes. Feature doc:
[app debug tools § The windows](../../../../docs/ft/coder/app-debug-tools.md#the-windows-scoping-to-the-operators-own).
