# 2026-12-20 — The create pane and dialog hand their starts off to the Progress tab

**Type:** Feature
**PR:** [#1281](https://github.com/uppin/tddy-coder/pull/1281) (`#start-tab` 8/8)

`useCreateSessionSubmit` streams through `useHandOffStart` and calls the required
`onHandedOff` on `started`; `CreateSessionDialog` passes it through and closes on it, its
`onCreated` running as `onSucceeded`. The pane renders no `CreateSessionStartProgress`, start
Cancel or post-`started` prompts. The store records per-attachment materialising percents on
the `HandedOff` for the tab. Detail: [start-progress.md](../start-progress.md)
§ Handed-off starts (the modal, the pane and the dialog).
