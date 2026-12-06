# 2026-12-06 — A session's hosts roster emits watchable `host` activities

- A new watch kind **`host`**. The roster owner's session receives one activity per
  change of a host on its roster: scheduled shutdown set (`shutdown scheduled for
  18:30`) or moved earlier, extended (`shutdown extended to 18:30 (was 17:30)`),
  cancelled, added to the roster by hand, started, stopped, unreachable (with the
  reason, told once 15 s into an outage) or reachable again (`reachable again after
  3m`), and a start/stop task ending (`start task m-1a2b finished (exit 0)` /
  `stop task m-1a2b failed: coder exited with status 1`).
- Events come from the roster poller's successive views — so a change made in Coder's
  own UI is seen on the next poll — and from lifecycle-task outcomes. A watch with
  `kinds: ["host"]` receives them, `WaitSessionWatchEvents` surfaces them, an idle
  orchestrator is woken by them, and automations' event triggers and the monitor take
  the kind.

(#1127, `#host-roster` 8/10)
