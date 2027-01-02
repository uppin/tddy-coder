# Post-mortem: frozen cursor-cli session ignored SIGTERM (session 01a24982-d0ea-73f1-b30a-cff48283f5c4)

> **Superseded root cause:** the peer review
> [2026-12-06-frozen-cursor-session-postmortem-review.md](2026-12-06-frozen-cursor-session-postmortem-review.md)
> refutes this document's read-poll root cause. The review's revised root cause and recommendations
> supersede this post-mortem. The body below is kept as originally written.

**Date:** 2026-12-06
**Subject:** Session "Metrics tools (#1144) — GLM" (`cursor-cli`, `glm-5p3-flash`), worktree
`/Users/mantasi/Code/tddy-coder/.worktrees/feature-bounds-metrics-tools`, agent pid 16808,
spawned 06:01:03 local, killed 10:49:24 local (`ran=17300.8s` ≈ 4 h 49 m).
Investigation read-only; no process was signalled by the investigator.

## Timeline (local, UTC+2)

| Time | Event | Evidence |
|------|-------|----------|
| 06:01:03 | Session spawned, cursor-cli pid 16808, worktree `feature-bounds-metrics-tools` | daemon log `spawn_tool: registered … pid=16808` |
| 06:06–06:30 | LiveKit terminal exposure up, viewer leaves 06:25:32, `lost its host` + `broadcast publish failed` 06:30 | daemon log |
| 06:40–08:41 | Agent locked in a read-poll loop on terminal mirror `371144.txt` (131 KB): **2,196 Read executions**, results totalling **173.8 MB** returned into the tool stream; one call id (`chatcmpl-tool-aabdffba…`) re-attempted every ~3 s for **40 minutes** (774 `running` records, 07:54:51→08:34:09, never completed) | `agent-activity.jsonl` |
| 08:41–10:04 | Polling moves to `371146.txt` (119 KB): **1,139 executions**, 79.5 MB returned | `agent-activity.jsonl` |
| 10:15–10:32 | Polling of `371148.txt` (147 reads) then `371149.txt` — the `./dev cargo clippy -p tddy-session-activity` wait | terminals/*.txt, activity log |
| 10:25–10:27 | System-wide memory pressure already visible: tddy-desktop WebKit `Memory pressure relief` every 30 s, runningboardd jetsam errors | unified log |
| **10:32:54** | **Last activity record: `Read` on `terminals/371149.txt` status `running` — never completed. TUI frozen from here** (terminal mirrors stop writing at 10:32; stream offset frozen at 97,187,757) | `agent-activity.jsonl`, terminals |
| 10:35–10:46 | Daemon itself stays up but shows machine-wide stress: repeated `snapshot_worktree: no time left for git …`, `blocking lane is full — refusing` | daemon log |
| 10:46:37 | `SignalSession: sending signal 15 to pid=16808` (#1) — no effect | daemon log |
| 10:48:36 | SIGTERM #2 — no effect | daemon log |
| 10:49:01 | SIGTERM #3 — no effect | daemon log |
| 10:49:24 | Operator SIGKILLs the process in Activity Monitor (~50 GB shown). Daemon: `main exited … outcome=terminated by signal Killed: 9 ran=17300.8s` | daemon log |
| 10:50:31 | Session resumed as new pid 43003 | daemon log `resume_guard` |

## Process-tree / state findings

- At investigation time (post-kill) no trace of the old tree remains: pid 16808 gone; the old
  session shells (pids 80206, 32885 — the `./dev cargo clippy` runs in terminals 371148/371149)
  are gone too; no orphans and no zombies with ppid 16808.
- The machine: `hw.memsize` 32 GB; `vm.swapusage` **total 19.5 GB, used 18.0 GB** (still, an hour
  after the kill). A ~50 GB process on a 32 GB machine means the agent's RSS+swap far exceeded
  physical RAM — the box was in hard swap thrash during the freeze.
- pmset: **0 sleeps since boot (2026-12-04 17:41)**. The machine never slept during the session;
  `PreventUserIdleSystemSleep` was held throughout. App Nap did **not** cause this freeze — the
  operator's earlier "App Nap slowed calls" observation is real but separate; today's earlier
  daemon 300 s timeouts (`00:13:31`, `01:02:17`, `01:18:28`: "primary checkout … timed out after
  300s") show the machine was already slow this morning, consistent with chronic memory pressure
  from many concurrent sessions.
- The tddy daemon itself never stalled: it kept dispatching RPCs, logged normally through the
  freeze window, delivered the SIGTERMs, and noticed the SIGKILL exit. The pty reader on the
  daemon side was fine — the terminal mirror files stopped growing because the *writer* (the
  agent TUI) stopped producing.

## Root cause (hypothesis with evidence)

**A multi-hour unbounded read-poll loop drove the cursor-agent node process past physical RAM
into swap thrash; the thrashing process could no longer run its SIGTERM handler.**

Evidence chain:

1. The agent's pattern for "Waiting … for shell" is to poll the terminal mirror file
   (`~/.cursor/projects/…/terminals/<id>.txt`) instead of blocking on a wait tool. Over the
   session it executed **3,671 Reads of terminal mirror files**, returning **257 MB** of terminal
   text into the tool-result stream — including full re-reads of the same unchanged 131 KB /
   119 KB files hundreds and thousands of times.
2. One Read call on `371144.txt` was stuck/re-attempted every ~3 s for 40 minutes without ever
   completing (774 `running` records, 07:54–08:34) — the first visible degradation.
3. Session activity rate halves from ~08:42 onward (40+/min → ~20/min → ~10/min) — progressive
   slowing of the agent process as its memory footprint grew, matching the operator's "calls
   getting slower" observation.
4. The machine has 32 GB RAM and 18 GB swap in use; the operator measured ~50 GB on the agent
   process. Node accumulating the polled terminal text (with per-request serialization copies and
   GC churn) plus concurrent `cargo clippy`/rustc debug builds (the 5-package loop in terminal
   371148 was still running at the freeze) pushed total demand past RAM+swap capacity.
5. At 10:32:54 the last tool call (`Read` on `371149.txt`, a 583-byte file) never completed: the
   process was no longer making progress. Typed text showed no echo because the TUI event loop
   was starved, not because the pty was broken.

**Why SIGTERM did not end it.** Three SIGTERMs were delivered by the daemon (10:46:37, 10:48:36,
10:49:01) to pid 16808 and produced nothing for 2 m 47 s. A signal is only *handled* when the
target gets scheduled; a ~50 GB thrashing process on a 32 GB machine pages almost continuously
and its user-space graceful-shutdown path (node/cursor-agent installs handlers to restore the
terminal) never got enough CPU to unwind. SIGKILL needs no user-space cooperation, so the
operator's kill ended it instantly.

## Recommendations (operator decides; nothing was changed)

1. **Daemon: escalate SIGTERM → SIGKILL.** `TerminateSession` sends signal 15 and waits
   indefinitely. After a grace period (30–60 s) with no exit, send SIGKILL to the child (and then
   the process group). This would have turned a 25-minute frozen session + operator intervention
   into a self-healing 1-minute one.
2. **Daemon: watch child memory.** The daemon knows its session pids. Poll RSS (e.g. every 30 s)
   and log + alert at a threshold (say 4 GB), optionally auto-terminate at a hard cap (say 8 GB).
   A 50 GB process never develops without hours of warning — 2,196 reads of one file was visible
   in `agent-activity.jsonl` in real time.
3. **Give agents a blocking wait tool** (or make the existing shell-wait surface block): a
   "wait until terminal output changes / command exits, timeout N s" primitive would remove the
   read-poll loop entirely. The poll loop is the memory-growth engine; today it exists only
   because waiting requires polling.
4. **Bound terminal reads.** The mirror files reached 131 KB and were returned whole, 2,196
   times. Cap Read results on terminal files (e.g. last 8 KB + a truncation notice), or expose
   `tail` semantics, so a buggy poll loop cannot pump a quarter-gigabyte into an agent context.
5. **Detect degenerate polling.** tddy already records every tool call in `agent-activity.jsonl`.
   A cheap watchdog (same call_id or same file read > N times in M minutes) could inject a
   message telling the agent to stop polling and wait.
6. **Operator hygiene.** On the 32 GB host, running several concurrent sessions each with
   `cargo clippy`/rustc debug builds plus Electron apps (Chrome, tddy-desktop WebKit at ~2 GB
   res+swap) leaves no headroom. Fewer concurrent builds (the one-build-at-a-time rule the
   operator already imposed needs enforcement at the daemon level, not by convention) or more RAM
   would have kept thrash away even with the leak.

## Related

- `agent-activity.jsonl` duplicated every tool call into `running`+`completed` records with
  `started_unix_ms=0` on the completed side — that double-writing is what makes the raw counts
  (7,351 vs 3,671 executions) differ; the analysis above uses `running` records only.
- Earlier same-day daemon instability (300 s start timeouts, `Connection refused` IPC) is being
  investigated separately (docs/dev/todo/2026-12-05-daemon-instability-investigation.md, another
  session).
