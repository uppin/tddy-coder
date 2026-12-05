# 2026-12-05 — Mac daemon instability on 2026-12-04/05: CPU starvation, peer RPC timeouts, an out-of-memory event

**Category:** Investigation (no code changed)
**Source:** orchestrator `01a20f10` reported seven symptoms. Evidence comes from `~/.tddy/logs/daemon*`,
`~/.tddy/logs/webrtc*`, `~/.tddy/metrics/2026-12-05.sqlite`, `~/.tddy/sessions/*/agent-activity.jsonl`,
macOS `JetsamEvent-*.ips` reports, `pmset -g log`, `log show` (runningboardd) and live `ps`/`top`.

Times are local (+02:00). Log line timestamps carry no date: **run E** covers 12-04 17:41 → 12-05 17:31
and **run F** covers 12-05 17:52 → now (see §0). Every fix below is queued separately; this record
only explains what happened.

## Summary — the root causes

| # | Root cause | Symptoms it explains |
|---|---|---|
| R1 | **The Mac is far over capacity.** Load average stayed at 88–125 on 12 cores for the whole period. PIDs wrap every ~4 min, i.e. roughly 400 process starts/s. There were 6 rust-analyzers at ~5.8 GB each, a 5.7 GB VM, builds and clippy. **The daemon's process runs at scheduler priority 4** (macOS background band; its own spawn worker runs at 31), so it is the first thing starved. | 1, 4, 5, 2, 3 (partly), 6 (partly) |
| R2 | **Starvation stops the daemon for minutes at a time.** There are periods with no log lines, no metrics samples and no CPU. A Unix socket whose accept loop does not run fills its backlog, and macOS then answers `ECONNREFUSED`. | 1 (`os error 61`), 4 (calls over 120 s) |
| R3 | **Peer RPC over LiveKit is fragile and long-waiting.** The local LiveKit connection drops and reconnects many times an hour (up to 529 signal connects/h). Some of those reconnect attempts fail with *no native root CA certificates found*. Each forward waits up to 30 s, and the eligible list is emptied for 2–6 s on every local disconnect. A `ListSessions` forward to udoo runs every ~2 s, all day. | 5, 2 |
| R4 | **The project-home check depends on R3.** A call for a session on another host is refused with PERMISSION_DENIED when no peer confirms it within 30 s. A slow or reconnecting peer reads as "not a project home". | 2 |
| R5 | **A `WaitSessionWatchEvents` stream lease lasts 15 s after the last call,** but an agent's next call comes 14 s to 28 min later. Often the previous call was moved to the background at the 120 s MCP limit. | 6 |
| R6 | **Nothing bounds memory.** The index daemon starts one rust-analyzer per worktree root and never reaps them. There is no RSS limit on session children. On 12-05 17:32 one `node` child of a session reached **~125 GB**; macOS killed 2,836 processes, and the Desktop daemon stopped logging and was restarted. | 7 (the host death) |
| R7 | **Misleading error text.** The 300 s *create worktree* error blames the spawner and `pre_exec`/`initgroups`, but the worktree cut runs on the tokio blocking pool and calls a network `git fetch` with no timeout. | 3 (misdiagnosis) |

## Update: what triggers the stalls, and why they started on 12-04

**Trigger: the screen was locked (display off) while Amphetamine kept the Mac awake.** Tddy Desktop
hosts the daemon inside a GUI app process, so when its window is not visible macOS naps it:
scheduler priority 4, with timers and I/O throttled. Display on/off times are from
`pmset -g log`. Across runs E and F:

| display | hours | log lines/min | silent gaps ≥45 s | LiveKit reconnecting |
|---|---|---|---|---|
| on | 15.1 | 411 | **0** | 2.8/h |
| **off** (Mac awake) | 10.9 | 183 | **26 (45 min)** | 15.6/h |

- On 12-05 the display went off at 18:32:18 and on at 19:55:17. Daemon CPU use collapsed at 18:33,
  the stall ran 18:35–18:44 (the `os error 61` window), the process was at PRI 4 at 19:40 and back
  at PRI 55 at 19:58.
- The other display-off windows are 12-04 18:29–19:56 (the worktree timeouts and the 19:25
  project-home refusal), 12-05 00:16–06:30 (the overnight stalls and the burst of calls over 120 s)
  and 12-05 12:55–14:20.

**Locking with Amphetamine is not new, but stalling under it is.** The display was off with the
Mac awake for 5–6 h on the nights of 11-29 and 11-30, and on 12-02, 12-03 and 12-04. The old build
(run A, 12-02 11:16 → 12-04 14:33) went through three such windows with **no** stall:

| window (display off, Mac awake) | build | log lines/min | gaps ≥45 s | longest gap |
|---|---|---|---|---|
| 12-02 20:22–22:51 | A | 234 | 0 | 16 s |
| 12-03 18:28–21:18 | A | 291 | 0 | 13 s |
| 12-04 01:10–05:34 | A | 266 | 0 | 21 s |
| 12-05 00:16–06:30 | E | 171 | **9** | **216 s** |

macOS was not updated. What changed is the workload behind the napped daemon:

1. **Six `./run-index-daemon` instances started by agents and never stopped.** Each holds a warm
   rust-analyzer of ~6 GB, on a Mac with **32 GB** of RAM (`hw.memsize`). Their pid files in
   `$TMPDIR` show when each was started, one per #bounds node worktree:

   | pid file | checkout |
   |---|---|
   | 12-04 19:09 | `cursor-cli-01a240fa` |
   | 12-04 21:42 | `feature-bounds-activity-frame` |
   | 12-05 00:01 | `feature-bounds-home-snapshot` |
   | 12-05 01:39 | `feature-bounds-discovery-tick` |
   | 12-05 08:03 | `feature-bounds-metrics-store` |
   | 12-05 11:58 | `feature-bounds-watch-sessions` |

   `run-index-daemon` uses `setsid` and has no idle stop, so these sit outside the daemon's own
   30-minute index-daemon reaper. Their logs all end at 17:37 on 12-05. The 05:14 Jetsam report
   already shows ~14 GB in the compressor and under 1 GB free. These six rust-analyzers are the ~35 GB
   seen in §7, not daemon-managed ones.
2. **Main sessions are no longer auto-stopped when idle.** Since #automations 1/4 (#1096,
   2026-12-03 06:31: *"main is no longer auto-stopped"*), run A stopped 27 sessions itself
   (7 `project-home auto-stop` lines), while run E stopped 8 and started 64. More live sessions mean
   more PTY threads, session-room git polls and agent processes running all night.

A daemon at background priority keeps up on a lightly loaded Mac. It stops answering for minutes
when the Mac is ~10× over capacity and swapping, which is what the overnight #bounds streak produced.

**rust-analyzer is started eagerly, not on first use.** Two paths start it:

- **The daemon warms every new session's worktree.**
  - `IndexWarmupObserver::worktree_ready` (`packages/tddy-daemon-rpc/src/code_index_warmup.rs:140-149`,
    wired in `packages/tddy-daemon/src/runtime/mount_host.rs:384-392`) fires `code_index.Warm` as
    soon as a started session's worktree exists. That has been the case since #live-plan
    (`af5020167`, 2026-10-04), so the session header can show index progress while the session
    starts.
  - Each warm spawns a rust-analyzer in the daemon's index daemon: 23 warms over 19 roots in run E,
    21 of them on roots with no index yet.
  - None is ever reaped on its own. The index daemon never calls `reap_idle`, so they live until
    the whole index daemon has been idle for 30 minutes, which rarely happens while sessions keep
    starting.
  - This contradicts the start-on-first-use requirement. (`code_index.WatchRoot`, used by the
    session header and the Code pane, is passive by design and starts nothing.)
- **Agents start `./run-index-daemon` themselves.** The six long-lived instances above each began
  with a `warm` and then `anchors` (the `tddy-tools restructure` flow). That is first use, but
  nothing stops them afterwards.

**Add to the follow-ups:**
- Remove the start-time warm, or make it opt-in, so rust-analyzer starts on the first
  code-navigation or restructure request. Reap idle roots inside the index daemon.
- Opt Tddy Desktop out of App Nap. It hosts a server, so its priority must not follow window
  visibility.
- Give `run-index-daemon` an idle stop, or have agents stop it (`--stop`) when their stage ends, and
  cap how many run at once per machine.

## 0. Host timeline (restarts)

| Run | Log file | From → to | How it ended |
|---|---|---|---|
| A | `daemon.2026-12-04T14-50-12` (120 MB) | 12-02 11:16 → **12-04 14:33:58** | The log stops mid-flow, with no `daemon stopped` line. Next start was 14:50:12. |
| B | `daemon.2026-12-04T17-27-42` | 12-04 14:50 → 17:27:09 | Clean: `[tddy-desktop] daemon stopped`. The Mac was asleep (clamshell) from 15:05 to 15:41 (`pmset`). |
| C | `daemon.2026-12-04T17-30-36` | 17:27:43 → 17:30:03 | Log stops. |
| D | `daemon.2026-12-04T17-41-59` | 17:30:36 → 17:32:36 | Log stops. **The Mac shut down at 17:38 and booted at 17:40** (`last reboot`, `kern.boottime`). |
| E | `daemon.2026-12-05T17-52-32` (74 MB) | 12-04 17:41:59 → **12-05 17:31:25** | Log stops. **Jetsam event at 17:32:23** (§7). The process (pid 6576) was still alive in that report. |
| F | `daemon` | 12-05 17:52:32 → now | The app was reinstalled at 17:52:08 (bundle mtime). This build has #bounds 1–5 and 7–9 (it contains the `coder.parked_followers` limit from #1141), but **not** #bounds 6 (#1138, merged 18:25). |

No `tddy-desktop` crash report exists. The runs that just stop (A, C, D, E) were killed (force quit or
SIGKILL) or wedged and then replaced; none of them panicked (`panicked` is never logged).

## 1. Tool IPC "Connection refused (os error 61)"

**Evidence.** The only `os error 61` results on these days are in the Claude transcripts, all from
run F:

```
2026-12-05T16:40:03Z  orchestrator 01a20f10   {"error":"tool ipc connect: Connection refused (os error 61)"}
2026-12-05T16:43:30Z … 16:43:36Z  session 01a24269 (4×)  same
```

16:40–16:43 UTC is **18:40–18:43 local**. In run F the daemon log has 7 lines at 18:34, 1 line in
18:36, **none from 18:37 to 18:41**, and 1 at 18:42:00. The metrics sampler has a matching gap
(18:35:23 → 18:44:28). `process_cpu_seconds_total` barely moves (1202 → 1209 s). The socket was the
same file the whole time (`$TMPDIR/tddy-agent-tools-40836-0.sock`, created 17:52), and
`accept failed` is never logged.

**Cause.** R2. The daemon process was not being scheduled, so `serve()` in
`packages/tddy-daemon-kernel/src/agent_tool_sockets.rs:444` did not call `accept`. The listen backlog
filled, and macOS refuses new connections on a full Unix-socket backlog. It is **not** a stale
socket path in these cases.

**Latent problem in the same code (not what happened here).**
- The embedded socket path contains the pid and a counter (`agent_tool_socket.rs:26-35`).
- If `accept` ever fails, `serve` returns and leaves the socket file behind (`agent_tool_sockets.rs:444-460`).
- The next `ensure_bound` binds a **new** path (`:306-360`).
- Agents already running keep `TDDY_REMOTE_DAEMON_SOCKET` pointing at the old file
  (`tddy-session-tool-client/src/rpc_transports.rs:76-78`, `lib.rs:285-297`).
- The same applies after a Desktop restart, for agents that outlive it in tmux
  (`svc_reattach_live_tmux_tabs.rs:60` cannot change their environment).

## 2. PERMISSION_DENIED "no daemon confirms session … as a project-home session"

**Evidence.** Three refusals, all `ReadSessionTerminal` by the orchestrator, at 12-04 19:25:05 (10 s),
12-05 01:55:05 (52 s) and 06:25:17 (54 s). Each was the result of an `ExecuteTool` forwarded to
udoo:

```
01:55:05.372 [rpc] engine dispatch service="exec_tools.ExecToolService" method="ExecuteTool"
01:55:05.421 [tddy_host_service::peer_routing] ExecuteTool: forwarding RPC to remote daemon_instance_id=mantas-udoo-ros
19:24:51.451 [tddy_livekit::participant::serve] [LiveKit] ConnectionStateChanged Reconnecting   ← 14 s before the 19:25:05 refusal
```

**Cause.** R4, on top of R3.
- `serve_project_home_for_caller_held_elsewhere`
  (`packages/tddy-daemon-rpc/src/exec_tool/project_home_remote.rs:57-158`) asks every eligible peer
  for its `ListSessions` (`ask_every_peer_for_sessions`, `:162-188`). Each ask is capped by
  `peer_forward_timeout_secs` (30 s, `tddy-daemon-kernel/src/peer_forwarding.rs:106`).
- A peer error is only logged at info and skipped (`:206-212`). The call is then refused at
  `:234-237`.
- So "the confirming daemon was slow, reconnecting, or not in the eligible list" becomes "permission
  denied". The confirming daemon here is this Mac, reached back from udoo; its LiveKit link
  reconnected right before the 19:25 refusal.
- The confirming `ListSessions` itself runs "read and enrich" with a 300 s budget
  (`tddy-agent-launch/src/session_coordinate_handlers.rs:346-378`), longer than the 30 s it is given.

## 3. StartSession "create worktree: timed out after 300s (spawner: …)"

**Evidence (run E, 12-04):**

```
18:46:16.469 setup_worktree_for_session_with_optional_chain_base: repo=/Users/mantasi/Code/tddy-coder session_dir=…/01a241f3-… chain_opt_in=false
18:51:16.488 [ERROR] start_cli_harness_session: create worktree timed out after 300s (spawn_worker_request_timeout_secs); blocking task may still run in the pool
18:55:08.548 setup_worktree_for_session_with_optional_chain_base: … session_dir=…/01a241fb-… chain_opt_in=false
19:00:08.545 [ERROR] start_cli_harness_session: create worktree timed out after 300s …
```

Both sessions had `branch_worktree_intent: new_branch_from_base`. Neither logs anything between the
start and the timeout, and neither worktree was ever created (each session dir holds only
`changeset.yaml`). During the same minutes LiveKit could not reach its server:
`validate request timed out` at 18:46:14, 18:47:37, 18:49:34 and 18:49:50, and `common_room` rejoin
failures. That points to a network stall, which hangs the fetch.

**Cause.** R7 together with R1/R3.
- `create_session_worktree` (`packages/tddy-session-split/src/service_util.rs:199-216`) runs
  `setup_worktree_for_session_with_optional_chain_base`
  (`tddy-session-worktree/src/worktree.rs:205`) inside `spawn_blocking_with_timeout` (`:219-245`).
- That function does a network `git fetch` with **no timeout of its own**
  (`tddy-git/src/remote.rs:124`), then `git worktree add`.
- The 300 s cap is `spawn_worker_request_timeout_secs`. The `"spawner: child I/O paths …
  pre_exec/initgroups"` hint at `service_util.rs:239` is hard-coded into **every** timeout, although
  the spawn worker is not involved here (`tddy-spawn/src/spawn_worker/serve.rs` serves each request
  on its own thread).
- After the timeout the fetch keeps a blocking-pool thread (`blocking task may still run`).

## 4. MCP tool calls over 120 s (ClearWorktree, work_item_add, ReadSessionTerminal, …)

**Evidence.** There were 115 "still running after 120s … moved to the background" results across
sessions. By tool: WaitSessionWatchEvents 40, ReadSessionTerminal 12, SendSessionMessage 10,
work_pr_read 8, StartSession 7, ClearWorktree 4, DeleteWorktree 4, and others. They cluster at
12-04 11h (8), 21h (7), **12-05 00h (28)**, 18h (15) and 19h (24). Daemon log gaps of 45 s or more
in run E fall at 18:36–18:40 (12-04), 00:25 (216 s), 01:39 (139 s), 03:34–03:38, 05:05–05:19 and
13:01 (197 s). In run F they fall at 18:42 (326 s), 19:04 and 19:09 (185 s). This session's first
`tddy-tools send` and `rename-session` also timed out after 30 s.

**Run F metrics** (`~/.tddy/metrics/2026-12-05.sqlite`; daemon RSS stays at 77–340 MB):

| time | tokio_alive_tasks | rpc.server.in_flight | cpu s | fds | threads |
|---|---|---|---|---|---|
| 17:53 | 554 | 25 | 17 | 183 | 47 |
| 18:10 | 33,851 | 216 | 528 | 347 | 155 |
| 18:32 | 87,225 | 497 | 1178 | 692 | 188 |
| 18:44 | 88,805 | 492 | 1209 | 371 | 161 |
| 19:29 | 88,926 | 551 | 1328 | 450 | 160 |

- CPU use falls from ~30 CPU-s/min to ~2 CPU-s/min at 18:33 and does not recover.
- Live tokio tasks grow about **1,700 a minute** with no plateau until the starvation sets in.
- `rpc.server.in_flight` only rises.
- Live check at 19:40: the main `tddy-desktop` (pid 40836) has **PRI 4**, 0.0 % CPU, and 67 of 181
  threads *runnable*. Load average is 102/115/120 on `hw.ncpu=12`.
- `top` is led by clippy-driver, mds_stores, python, the Virtualization VM and rustc×12.

**Causes.**
- **R1/R2: CPU starvation, not a CPU hog.** The daemon lives inside a GUI app process, and macOS puts
  it in the background band. Nothing in `packages/tddy-desktop` opts out of App Nap or sets a QoS
  class (no `beginActivityWithOptions`, `NSAppSleepDisabled` or `LSAppNapIsDisabled`). runningboardd
  logs "AppNap adapter assertion" for the process. **Not yet proven:** whether the PRI 4 band comes
  from App Nap itself or from another QoS demotion.
- **Blocking work with no timeout.**
  - ClearWorktree runs `DaemonProjectHome::clear_worktree` on a plain `spawn_blocking` with no
    timeout (`exec_tool/project_home/lifecycle.rs:75-92`).
  - ReadSessionTerminal first runs `rows()`, a full scan of the session directories with changeset
    reads and no timeout (`exec_tool/project_home.rs:470-480`, `project_home/listing.rs:15`). There
    are 460 session dirs.
  - work_item_add runs `ops::run` on `spawn_blocking` with no timeout
    (`exec_tool/work_queue_tools.rs:506-516`).
- **Unbounded periodic git.**
  - Every session room polls 4 git children every 2 s (`session_room.rs:1509-1534`;
    `config/timings.rs:48-65`), with **no cross-room cap**. This produced thousands of
    `snapshot_worktree: … did not answer / no time left` warnings.
  - The QueryBranch lane is capped at 4 permits
    (`tddy-daemon-rpc/src/work_queue/blocking_lane.rs:138`) and refused 18,310 times in run E
    (769/h) and 1,022 times in run F (638/h). #bounds 5 did not change the rate.
- **Possible leak (open).** `tokio_alive_tasks` and `rpc.server.in_flight` grow throughout run F.
  - `in_flight` counts long-lived streams as well (`tddy-rpc/src/server_engine.rs:307,355`), so its
    level alone does not prove a leak. A monotonic climb from 25 to 570 in 90 minutes, after #bounds
    8 (#1140), still needs a per-method breakdown.
  - The task growth (~28 per second) does not match any single logged activity. The constant
    candidates are the 500 ms peer-sync tick, the 2 s per-room poll and the ~2 s ListSessions
    forward to udoo. It needs a task dump (tokio-console or a task-count-by-spawn-site metric).

## 5. Peer forwarding to mantas-udoo-ros: "RPC participant did not answer" / "not in the eligible daemon list"

**Evidence (run E, all day; per hour):** LiveKit `Reconnecting` and `Disconnected` events, peer
`did not answer` lines, and ListSessions forwards.

```
hour  reconnecting/disconnected/did-not-answer/ListSessions-forwards
00    25/20/550/972     07  24/3/73/1581     12  61/0/235/1688     13  27/33/258/968    16  0/0/993/1795
```

- `forwarding session.SessionService/ListSessions to daemon mantas-udoo-ros timed out after 30s`
  appears 278 times. `ListSessions: daemon mantas-udoo-ros did not answer: it did not answer within 3 s`
  appears 930 times.
- `webrtc.2026-12-05T17-52-32`: signal connects per hour peak at 307 (12-05 00h), 529 (13h) and 191
  (12-04 18h).
- The top webrtc errors are `restarting connection failed: signal failure: validate request timed
  out` (1,259), `signal connection timed out` (1,068), **`no native root CA certificates found`**
  (633), `pc_state failed` (265) and `ping timeout` (147).
- The daemon log carries matching `native root CA certificate loading errors: … failed to load user
  trust settings … code: -36` (rustls-native-certs reading the macOS keychain fails). The 17:32
  Jetsam report shows `trustd` and `secinitd` among the processes killed for memory.
- Tool-side: `peer is not in the current eligible daemon list` appears 10 times (12-04 13:10 and
  15:03; 12-05 03:39–05:10 and 19:14–19:26), and `RPC participant did not answer` 13 times. They
  match hours with local reconnects.

**Causes.** R3.
- **Not in the list.** The eligible list is rebuilt from the common room. On a *local* disconnect,
  `registry.clear()` empties it for 2 s (6 s after DuplicateIdentity)
  (`packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs:874-890`). Every call in that window
  gets "not in the eligible daemon list".
- **Did not answer.** A peer whose discovery participant is present but whose RPC participant is
  wedged stays eligible, and each call to it waits the full 30 s
  (`peer_forwarding.rs:175,330-336`). On this side the RPC participant answers late because of R2.
- **Reconnect failures.** The system's own CA store is unreadable at times (macOS trust-settings I/O
  error under memory pressure), so the TLS handshake fails before it starts.
- **Constant load.** A ListSessions forward to udoo every ~2 s, all day (about 1,800 per hour), puts
  load on both daemons and on the link. It comes from the sessions drawer polling, which #bounds 6
  (#1138, not yet installed) replaces with a pushed stream.

## 6. Background WaitSessionWatchEvents waits dropped ("no wait … holds these watches")

**Evidence.** 39 refusals between 12-04 21:02 and 12-05 03:34 (orchestrator 4, `01a24269` 25,
`01a242ac` 8, …), with no daemon restart in that window. The gap between the end of the previous
wait call and the refused call:

```
01a20f10  12-04 21:02:48  137 s after a call backgrounded at 121 s
01a20f10  12-04 21:07:29   14 s after a call that returned after 84 s
01a24269  12-04 22:06:30 1702 s after a call backgrounded at 120 s
01a242ac  12-05 00:18:43  450 s after a call backgrounded at 121 s
```

**Cause.** R5.
- Stream leases live in memory and lapse `STREAM_LEASE_GRACE` = **15 s** after the last call
  (`packages/tddy-session-activity/src/session_watches/stream.rs:46,404`), and then the call is
  refused (`stream.rs:217-224`, `stream_call.rs:71-74`).
- Agents do not call again within 15 s. They think, run other tools, or, more often, the MCP client
  moved the previous call to the background at 120 s and the agent only comes back when that
  background task reports.
- A slow daemon (R2) adds to the gap.
- A daemon restart also drops every wait (`waits.rs:15-16`).

## 7. Host restarts and "terminated by signal Killed: 9"

**Evidence.**
- **The out-of-memory event.** `/Library/Logs/DiagnosticReports/JetsamEvent-2026-12-05-173227.ips`
  is dated 17:32:23 and names `largestProcess: node`. That report lists 2,836 processes killed
  (1,731 idle-exit, 1,095 jettisoned, 10 vm-compressor-space-shortage), a full compressor, and 11,720
  free pages.
  - The Tddy Desktop coalition (804) held **302 processes, about 169 GB resident**: 59 git, 39 ssh,
    23 node, 15 coder, 9 claude, 6 tddy-index-daemon, 6 rust-analyzer (5.5–5.9 GB each, about
    35 GB), and **`node` pid 91622 at 8,181,497 pages, about 125 GB**.
  - pid 91622 had 369 s of CPU time and had been alive about 53 minutes, so it started around 16:39.
    (The cursor-cli session that used pid 91622 on 12-05 at 08:32 had already exited at 09:26; this
    is a reused pid.) Which session started it is **not identified**: the vitest/tsc call at 16:39
    from `01a24673` completed normally at 16:40:44.
  - Run E logged its last line at 17:31:25, about a minute before the report, while pid 6576 was
    still alive at 1.28 GB. The next host started at 17:52.
- **The earlier Jetsam event** (12-05 05:14:20) killed only `knowledgeconstructiond`. Its largest
  process was rust-analyzer, and the same 6 rust-analyzers held about 33 GB.
- **SIGKILLed sessions.** Across runs A–F the session exit outcomes are: exit code 143 ×56, stopped by
  the daemon ×35, exit 1 ×23, exit 0 ×19, SIGTERM ×12, exit 2 ×4, **SIGKILL ×2**.
  - 12-04 18:13:40 `01a240fa` (cursor-cli, pid 84839, ran 1739 s): no SignalSession before it and no
    Jetsam report at that time, so the sender is **unknown**.
  - 12-05 09:26:06 `01a24425` (cursor-cli, pid 91622, ran 3194 s): `SignalSession: sending signal 15`
    at 09:25:26, then SIGKILL 40 s later.
  - `SignalSession` sends one `kill()` and does not escalate (`svc_signal_session.rs:85-125`). The
    tmux path escalates after 5 s (`tmux_agent_end.rs:21,61-80`). The 40 s SIGKILL therefore came
    from elsewhere: the agent's own wrapper, an operator, or a second signal. It is not memory
    pressure.
- **12-04.** The Mac **rebooted at 17:38–17:40** (a clean shutdown in `last`). Runs C and D were short
  start/stop cycles just before it.

**Causes.** R6 for the host death; operator restarts for the rest.
- `tddy-index-daemon` starts one rust-analyzer per worktree root (`LspRegistry` keyed by root,
  `packages/tddy-index-daemon/src/main.rs:180-184`). It never reaps them: the TODO at
  `main.rs:48-61` says nothing in that process calls `LspRegistry::reap_idle`. The daemon reaps the
  whole index daemon only after 30 minutes with **no** activity on any root
  (`tddy-daemon/src/runtime/tasks.rs:315-328`).
- `LspRegistry` has no maximum count (`tddy-lsp/src/registry.rs`).
- There is no RSS or memory limit on any session child, and project-home idle-stop is retired
  (`config/sections.rs:195-205`). A single runaway agent child can therefore take the machine down,
  and the daemon with it.

## What #bounds changed (run E vs run F, rate per hour)

| signal | run E (no #bounds) | run F (#bounds 1–5, 7–9) |
|---|---|---|
| `named no git dir to stage` (#bounds 3) | 2/h | 0 ✅ |
| `could not broadcast an activity record` (#bounds 2) | 35/h | 15/h |
| QueryBranch `blocking lane is full` (#bounds 1/5) | 769/h | 638/h ⚠️ about the same |
| `is not measured: coder target …` (#bounds 9) | 384/h | 408/h ⚠️ about the same |
| LiveKit `set_metadata failed` | 24/h | 14/h |

#bounds 6 (#1138: the drawer follows a pushed WatchSessions stream) is **not installed yet**. It
should remove the ~2 s ListSessions forwards to udoo (§5).

## Suggested follow-ups (each its own changeset)

1. **Keep the daemon out of the background band.**
   - Opt Tddy Desktop out of App Nap (`NSProcessInfo.beginActivity(.userInitiated |
     .idleSystemSleepDisabled)` or `NSAppSleepDisabled`), or give the daemon's runtime threads a
     user-initiated QoS.
   - Better: run the daemon outside the GUI process. First confirm the PRI 4 cause with `taskinfo`
     or spindump.
2. **Bound the index daemon:** call `reap_idle` in-process and cap rust-analyzer instances, evicting
   the least recently used. Add a per-session memory watchdog that kills over-limit children and
   names them.
3. **Timeouts and errors.**
   - Give `git fetch` in worktree setup a timeout.
   - Drop the hard-coded spawner hint from `spawn_blocking_with_timeout` and name the actual stage.
   - Put `rows()`, `clear_worktree` and `work_queue ops::run` under timeouts.
4. **Project-home check:** tell "no peer answered" apart from "peers answered and none holds it",
   return UNAVAILABLE for the first, and allow the confirming ListSessions more than 30 s or use a
   cheaper call.
5. **Watch streams:** lengthen `STREAM_LEASE_GRACE` well past the 120 s MCP backgrounding limit, or
   renew the lease while a call is held.
6. **LiveKit:** load the root CAs once and cache them (and/or bundle `webpki-roots`) instead of
   reading the keychain on every reconnect. Do not empty the eligible list on brief local reconnects.
7. **Cap periodic git:** one global semaphore for session-room snapshots, and back off when snapshots
   time out.
8. **Find the source of the task/in-flight growth:** add a per-spawn-site task count and a per-method
   in-flight breakdown to the metrics store.
9. **Agent-tool socket:** keep the path stable across a re-bind, or re-advertise the new path to
   running agents (§1, latent).
