# 2026-12-06 — The Work Queue pane opens with the session's hosts roster

The session's Work Queue pane opens on a **Hosts** section: one row per host of the session's
roster, streamed whole by `HostService.WatchHostRoster` on the daemon that holds the session. A
row shows the host's label, kind (daemon / SSH / Coder / VM), origin ("auto · N sessions" for a
host the roster derived through sessions, "manual" for one added by hand) and state — running /
stopped / starting / stopping / failed, or `unreachable` with the probe's reason. A Coder host's
scheduled shutdown reads "stops 18:30 · in 2 h" with **Extend** +1 h / +4 h and **Cancel** where
the host's lifecycle advertises them; **Start** / **Stop** appear only where advertised and
applicable to the state, never as a dead button. The row shows the host's free disk (low marked;
a reading older than 30 min is worded with its age) and **Remove**; a host with a running
start/stop shows the task's live output inline (`TaskLogView`). **Add host** offers the daemon's
known hosts and derived hosts that are not on the roster yet.

Work item rows no longer carry the worktree disk cell added on 2026-11-30: free disk is a
property of a host, shown on its roster row — the queue shows where the work runs, the roster
shows what it runs on.

Feature: [session-drawer.md § Work queue sidebar](../session-drawer.md#work-queue-sidebar),
[hosts-screen.md](../hosts-screen.md) (the same kinds and ids).
