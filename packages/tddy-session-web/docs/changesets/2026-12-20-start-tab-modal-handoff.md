# 2026-12-20 — The modal's handed-off starts offer their retries in the Progress tab

**Type:** Feature
**PR:** [#1291](https://github.com/uppin/tddy-coder/pull/1291) (`#start-tab` 7/8)

`SessionsDrawerScreen` mounts `HandedOffStartsProvider`; on hand-off it adds the optimistic
start row and navigates to the start's Progress tab. `HandedOffStartActions` fills the tab's
failure-actions slot: a taken branch offers switch-to-owner, add-another-agent and
use-a-different-branch-name; a missing tmux offers **Start without tmux**. Each retry is a new
handed-off start. Behaviour: [session-drawer.md](../../../docs/ft/web/session-drawer.md) § New
session modal.
