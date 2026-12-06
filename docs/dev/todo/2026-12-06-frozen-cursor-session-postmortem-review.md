# Review: post-mortem of the frozen cursor-cli session (#1144), plus a second frozen session (#1159)

> **Reviews:** [2026-12-06-frozen-cursor-session-sigterm-ignored.md](2026-12-06-frozen-cursor-session-sigterm-ignored.md)
> (the post-mortem this document peer-reviews and corrects).

**Date:** 2026-12-06
**Reviewer:** Claude Code session `01a24a9a-a1da-7982-be1e-b203e4d1a25a`. Read-only throughout: no process was
signalled, nothing was built, nothing was committed.
**Reviewed document:** `.worktrees/investigate-frozen-cursor-session-1144/docs/dev/todo/2026-12-06-frozen-cursor-session-sigterm-ignored.md`
(the Cursor/GLM post-mortem).
**Subjects:**

- Session `01a24982-d0ea-73f1-b30a-cff48283f5c4`, "Metrics tools (#1144) — GLM". cursor-cli on `glm-5p3-flash-high`,
  pid 16808, SIGKILLed at 10:49.
- Session `01a24a3f-3a52-7023-890a-b52739838413`, "Terminal claim retry + visible error" (#1159). cursor-cli on
  `glm-5p3-flash-high`, pids 74771 → 17430 → 75820.

All times are local (+0200).

## TL;DR

The post-mortem's timeline and kill sequence are accurate. Its **causal story is wrong at the first link**:

1. **The agent did not poll the terminal file.** The model issued **zero** Read calls on terminal files. It waited
   correctly, through Cursor's own blocking tool `AwaitShell` (`CallDynamicTool`, `block_until_ms: 1200000`), 20
   times. Each "Read" in `agent-activity.jsonl` is one iteration of Cursor's *internal* poll inside `AwaitShell`,
   which re-reads the whole terminal file about every 3 s. Each iteration fires the `preToolUse`/`postToolUse` hooks
   under the *parent* call id. That is why one call id has 774 running/completed pairs.
2. **The 257 MB was never "returned into the context".** It is the sum of `content_length` over those internal
   re-reads: transient bytes, never sent to the model. The persisted chat store is 4 MB, and only 15 of its 973
   blobs contain terminal text.
3. **"Never completed" is false.** All 774 pairs of `chatcmpl-tool-aabdffba…` completed. That `AwaitShell` call did
   overrun its own 20-minute budget (it ran 39 m 18 s), and that overrun is the real early anomaly.
4. **The freeze was abrupt, not progressive.** pid 16808's network activity (mDNS lookups) ran at a steady ~30 a
   minute until **10:32:42.9** and then stopped dead. The "activity rate halving" in the post-mortem comes from
   longer gaps between AwaitShell polls, not from a dying process.
5. **Two processes froze in the same minute.** pid 74771, the #1159 session, stopped at **10:32:14–10:32:21**. Its
   only terminal file was a `ci-status.sh --watch` (no build). The host entered *critical* VM pressure at 10:30. A
   shared trigger is far more likely than two independent four-hour accumulations.
6. **Polling is not required for the blow-up.** #1159's first resume, pid 17430, **did zero terminal reads**. It froze
   after five minutes (last activity 11:01:21) and was SIGKILLed at 11:09 during renewed critical pressure.
7. **The SIGTERM explanation is half-right.** "Never got scheduled" is not plausible. At 10:37:54, in the same
   pressure window, a *healthy* cursor-cli node process (pid 57351) handled SIGTERM in 2.4 s. The frozen process's
   **own main thread / event loop was stuck**, so its JS SIGTERM handler could never run. It had been stuck since
   10:32, fourteen minutes before the first SIGTERM.

**Revised root cause (confidence: medium on the mechanism, low on the trigger).** cursor-agent `2026.12.04-3564be9`
(installed Dec 5 01:43) can enter a state where its main thread stops making progress while its footprint balloons.
That footprint is mostly off the V8 heap, because the main-isolate heap is capped at 4.09 GiB. Once stuck, it ignores
SIGTERM. Two sessions entered that state within 30 s of each other, at the onset of critical host memory pressure.
Both were inside AwaitShell's poll of a large (131 KB / 342 KB) background-terminal file. A third entered it with no
polling at all. What happens inside the process is **undetermined**: nobody took a `sample`, `footprint` or `vmmap`
before the kills.

## Claim-by-claim verdicts

| # | Post-mortem claim | Verdict | Evidence |
|---|---|---|---|
| 1 | Spawned 06:01:03, pid 16808; killed 10:49:24, `ran=17300.8s` | **Confirmed** | daemon log lines 226286, 376308 |
| 2 | SIGTERM ×3 at 10:46:37, 10:48:36, 10:49:01, then SIGKILL | **Confirmed** | daemon log 375024, 375893, 376170. mDNSResponder `DNSServiceCreateConnection STOP PID[16808]` at 10:49:21.342 marks the process's death |
| 3 | "The agent polled terminal-mirror files with Read instead of blocking" | **Refuted** | Cursor transcript (`agent-transcripts/4221fa38…jsonl`): 12 model Reads, none on `terminals/`. 20 `CallDynamicTool` → `cursor/AwaitShell` with `block_until_ms` 1,200,000 (one 300,000, one 45,000). The 20 terminal-read call ids in the activity log map one-to-one onto those 20 AwaitShell calls. Bursts last ~20 min each (06:54:23→07:14:22, 07:14:31→07:34:28, …) |
| 4 | 3,671 Reads / 257 MB "returned into the tool stream" | **Number confirmed, meaning refuted** | 3,646 terminal reads, Σ`content_length` = 257,210,616 B (my count, pre-kill). They are Cursor-internal re-reads, so the model saw 20 AwaitShell results, not 3,646 file bodies. Chat store `~/.cursor/chats/…/4221fa38…/store.db`: 973 blobs, 4.0 MB total, 15 blobs containing terminal text |
| 5 | Call `aabdffba…` "re-attempted every ~3 s for 40 min, never completed" | **Refuted** | 774 `running` **and** 774 `completed` records. Same call id = same AwaitShell call. True anomaly: it ran 07:54:52→08:34:10, double its 1,200,000 ms budget. That overlaps the first critical-VM-pressure burst (08:17–08:32) |
| 6 | "Activity rate halves from 08:42 — progressive slowing" | **Unsupported / misread** | Per-AwaitShell median poll gap: 2.8 s → 3.4 s → 4.8 s → 7.4 s → 9.4 s, which could be Cursor back-off or host slowness. Independent liveness signal: mDNS lookups by 16808 hold ~30/min through 10:00–10:32, then **stop at 10:32:42.9**. That is an abrupt stall |
| 7 | Last activity 10:32:54 `Read 371149.txt running`, never completed; terminal mirrors stop at 10:32 | **Confirmed** | Last record `running` at 10:32:54 with no matching `completed`. `371148.txt`/`371149.txt` headers: `running_for_ms` freezes at 08:32:54Z (10:32:54 local). Note: these files are written by **cursor-agent itself** (Cursor's background-shell output files), not by a tddy mirror |
| 8 | Node process grew past 32 GB RAM while concurrent cargo builds ran | **Unsupported** | No memory sample of 16808 exists. tddy's metrics store has no per-child series, and no diag report or memory-related kill was found for it. The ~50 GB is the operator's Activity Monitor reading. **The operator killed 16808 and 74771 within 3.5 s** (mDNS STOP 10:49:21.3 / 10:49:24.8), so which node showed ~50 GB is not established. Builds did run in 16808's background shells (a `./test -p` lasting 1 h 56 m, a clippy loop), but #1159 (74771) froze in the same minute with only `ci-status.sh --watch` in its background shell |
| 9 | "The host swap-thrashed" | **Partly confirmed** | Critical VM pressure (`system vm pressure critical: 1`): first at 08:17, dense 08:29–09:12, again 10:30–10:36, 10:44–10:51, and **10:54–11:09, after 16808 was dead**. Swap 20.1 / 21.5 GB used at 11:14. The compressor held ~63 GB of logical data (3.87 M × 16 KB pages). A 05:26 JetsamEvent shows the host already compressor-heavy before either session started. CrowdStrike Falcon's lifetime max was 22 GB, the tddy-desktop WebContent's 8.1 GB, a 6 GB `com.apple.Virtualization` VM. The pressure is **chronic and multi-source**, not one node process |
| 10 | SIGTERM failed because the thrashing process was never scheduled | **Refuted in mechanism** | pid 57351 (cursor-cli, session `01a24a7c…`) got SIGTERM at 10:37:54.8 and exited 143 at 10:37:57.2, in the same pressure window. pid 75820 (#1159 third run) exited 143 in 1.8 s at 11:23:50. A healthy cursor-agent honours SIGTERM promptly even under pressure. 16808's event loop had been stalled since 10:32:43, and node runs its SIGTERM handler on the event loop, so a stuck main thread never runs it. Not excluded but unevidenced: a stopped (T) state, or threads blocked in VM page-wait. Nobody captured `ps -o stat` before the kill |
| 11 | App Nap ruled out (0 sleeps since boot; PreventUserIdleSystemSleep held) | **Conclusion plausible, reasoning wrong** | App Nap has nothing to do with system sleep, so "0 sleeps" proves nothing about it. Better evidence: runningboardd logs `[anon<node>(501):16808] is not RunningBoard jetsam managed. This process will not be managed`, and the node's mDNS cadence was steady until an abrupt stop. App Nap throttles timers but does not stop a process dead for 14 minutes |
| 12 | pty ruled out; the writer (agent TUI) stopped | **Confirmed in substance** | The background-shell files stopped updating because cursor-agent (which writes them) stopped. tddy's daemon kept logging throughout. pty health itself was not tested, but nothing points at it |
| 13 | 10:25–10:27 WebKit "Memory pressure relief" every 30 s, jetsam errors | **Confirmed but not specific** | WebKit relief events run continuously from 07:10. runningboardd `memorystatus_control error` messages number in the thousands all day. Background noise, not a freeze marker |
| 14 | 10:35–10:46 daemon `no time left for git`, `blocking lane is full` | **Confirmed but chronic** | Both messages appear all morning (and on Dec 5 evening). The daemon was degraded throughout, not specifically at the freeze |
| 15 | `agent-activity.jsonl` double-writes running + completed | **Confirmed; it is by design** | One pair per hook pre/post. The real oddity is many pairs per call id, explained under claim 3 |

## Answers to the five questions

### 1. Is "3,671 Reads / 257 MB" a credible cause of ~50 GB?

**No.** 257 MB of transient reads spread over 4 h 49 m is ≈ 15 KB/s of garbage. V8 collects that easily, and it is
three orders of magnitude short of 50 GB. None of it was retained in the conversation (the 4 MB chat store). The
hook payloads add a multiplier, though. Each internal poll fires every configured `preToolUse`/`postToolUse` hook:
the tddy `session-hook` plus the user-level hooks in `~/.cursor/hooks.json` (bay-enforcer, orca, creator-kit
pre/post/post-read, paradev), about 10 process spawns per poll and ~36,000 over the session. Some payloads probably
carry the file body. That is still a few GB at worst, and only if leaked.

The bundled node (v26.13.1) has a **4.09 GiB V8 heap limit**. The launcher passes no `--max-old-space-size`, and
there is no `NODE_OPTIONS` in tddy's config or Cursor's bundle. A JS-heap leak would therefore have crashed with
"heap out of memory" long before 50 GB. Anything near 50 GB must be **off-heap**:

- `Buffer`/`ArrayBuffer` backing stores,
- native addons shipped in the bundle (`pty.node`, `file_service.darwin-arm64.node`, `merkle-tree-napi`,
  `node_sqlite3.node`, tree-sitter),
- worker threads, which have separate isolates with separate heap limits (`connect-pool-worker.js`, `diff-worker.js`,
  `pdf-worker.js`).

A synchronous native or JS loop that allocates off-heap would explain both symptoms at once: the event loop stalls
(no more mDNS, hooks or terminal-file updates) and the footprint grows without bound. This is a hypothesis.

**What Activity Monitor's "Memory" column counts:** `phys_footprint`, meaning dirty anonymous memory whether
resident, **compressed**, or **swapped out from the compressor**, plus some IOKit/graphics memory. It is not RSS. A
50 GB footprint on a 32 GB machine is entirely possible when most of it is compressed or swapped. At 11:14 the
compressor held ~63 GB of logical data and swap was 20.1 / 21.5 GB used.

### 2. Was the poll loop the agent's behaviour, or did tddy drive it?

**Neither.** The loop is **Cursor's `AwaitShell` implementation**, the blocking wait the model is supposed to use. The
model used it correctly. tddy did not drive the loop:

- tddy's activity records are written by **Cursor hooks** that tddy installs in `<worktree>/.cursor/hooks.json`
  (`tddy-tools session-hook`).
- The "terminal mirror" files are Cursor's own background-shell output files (`~/.cursor/projects/<proj>/terminals/<id>.txt`).

tddy is still a **passenger that adds load**: two `tddy-tools` spawns, two daemon RPCs and two activity writes per
internal poll, about 7,300 of each over this session.

### 3. Is the SIGTERM explanation sound?

**Only partly.** The kernel delivered SIGTERM, and node's handling of it (libuv signal pipe → JS handler that restores
the TUI) needs the main thread to return to the event loop. Evidence:

- The event loop had been dead since 10:32:43 (mDNS stopped, hooks stopped, the terminal-file `running_for_ms`
  froze).
- Other node processes on the same host handled SIGTERM in about 2 s during the same pressure.

So "never scheduled because of thrash" is the wrong mechanism, and "main thread stuck" is the supported one. Paging
may have slowed the stuck thread further.

Alternatives:

- **Stopped (T):** possible but unevidenced. No `ps` stat was captured, and nothing in the logs shows a SIGSTOP or
  SIGTTOU.
- **Blocked signal mask:** unlikely. Node does not block SIGTERM.
- **Handler waiting on something:** e.g. the TUI-restore handler blocking on a stuck write to the pty. It would
  look identical from outside and cannot be excluded.
- **Uninterruptible VM wait:** plausible as a contributor under compressor/swap exhaustion. It would not explain the
  hard stop at 10:32 by itself.

Next time, capture `ps -o pid,stat,wchan -p <pid>` and `sample <pid> 3` **before** escalating.

### 4. Is ruling out App Nap and the pty justified?

- **App Nap:** the conclusion is probably right, but the stated evidence (no system sleep) is irrelevant. The
  runningboard "will not be managed" lines and the abrupt (not throttled) stop are the real evidence.
- **The pty:** reasonable. The writer stopped, and the daemon side stayed healthy.

### 5. Are the six recommendations right and correctly prioritised?

| Original | Verdict | Revision |
|---|---|---|
| R1 SIGTERM→SIGKILL escalation in TerminateSession | **Right; should be P0** | `SignalSession` already accepts `SIGKILL` (`svc_signal_session.rs` `os_signal_of`). Only the escalation timer is missing in `TerminateSession` (`tddy-tool-engine/src/project_home_terminate.rs`) and the UI's Terminate. Signal the **process group** too: `kill(pid)` alone leaves cursor's background shells and their `cargo` children to SIGHUP luck |
| R2 Child RSS monitoring and cap | **Right; P0, but measure `phys_footprint`, not RSS** | RSS under-reports badly here (43003: RSS 273 MB vs footprint 354 MB + 90 MB compressed). Use `proc_pid_rusage(RUSAGE_INFO_V4).ri_phys_footprint`. Record it as a per-session series in the metrics store, which today has only daemon-self series. Also add a **liveness** signal (below), because a stuck process can sit at a low footprint |
| R3 Give agents a blocking wait tool | **Wrong premise** | One already exists (`cursor/AwaitShell`) and the agent used it. The defect is AwaitShell's implementation: a full-file re-read every 3 s, every hook fired per poll, budget overrun ×2. That is **upstream Cursor** |
| R4 Bound terminal-file reads | **Misdirected** | The reads are internal to Cursor. Upstream: AwaitShell should stat/seek-tail rather than re-read whole files, and should not fire tool hooks per internal poll. In tddy's control: advise agents to keep background-shell output small (guidance below) |
| R5 Degenerate-polling watchdog | **Repurpose** | A same-call-id repeat count is normal AwaitShell behaviour, so it would fire constantly. Instead build a **stall watchdog**: activity status `ExecutingTool` with no hook event for N minutes, *or* the session's newest Cursor terminal file `running_for_ms` not advancing, *or* (most direct) a hook `running` record whose `completed` never arrives while its poll cadence has stopped. Alert the operator. Escalate with R1 |
| R6 Daemon-enforced one-build-at-a-time | **Reasonable hygiene, not a fix** | #1159 froze with no build running. Worth doing for the chronic pressure, which also comes from CrowdStrike (22 GB max), a 6 GB VM, WebKit (8 GB max) and Chrome |

**Missing:**

- **M1. Forensics before the kill (P0, cheap).** When the stall watchdog fires, the daemon (or the operator)
  captures `ps -o stat,wchan`, `footprint <pid>`, `vmmap --summary <pid>` and `sample <pid> 3` into the session dir,
  and only then sends SIGKILL. Without this the next post-mortem will be guesswork again.
- **M2. Upstream Cursor bug report (P1).**
  - Include: cursor-agent `2026.12.04-3564be9` freezes with a growing footprint; SIGTERM ignored once frozen; two
    instances froze within 30 s; AwaitShell poll pattern and budget overrun.
  - Ask for: the AwaitShell implementation, why hooks fire per internal poll, and heap/native breakdown guidance.
  - Consider pinning back to `2026.12.02-5c6ebdc` (still installed) as an A/B test.
- **M3. Hook fan-out (P2).** Every internal poll fires every hook. Check whether the user-level `~/.cursor/hooks.json`
  entries (bay-enforcer, orca, creator-kit, paradev) must run for tddy-spawned sessions. tddy cannot remove corporate
  hooks, but can tell the operator about the fan-out.

**Where each belongs:**

- **tddy:** R1 escalation, R2 footprint series and cap, R5 as a stall watchdog, M1 forensics, R6.
- **Upstream Cursor:** AwaitShell's implementation (R3/R4), hooks firing per internal poll, the freeze/leak itself,
  SIGTERM handling while stuck.

## Second session: "Terminal claim retry + visible error" (#1159)

Session `01a24a3f-3a52-7023-890a-b52739838413`:

- cursor-cli, `glm-5p3-flash-high`, cursor chat `5925c5df-3bf2-4a82-85f2-75bddde89903`
- worktree `.worktrees/fix-terminal-claim-retry`
- parent process: tddy-desktop (pid 40836), which hosts the daemon

| Run | pid | Life | End | Terminal reads | Last activity | Liveness (mDNS) |
|---|---|---|---|---|---|---|
| 1 | 74771 | 09:26:54 – 10:49:24 (4,951 s) | **SIGKILL**, 0.7 s after 16808 | 201 reads, 37.2 MB, all on `737081.txt` (`timeout 5400 scripts/ci-status.sh --watch 1159`, 342 KB), via 2 AwaitShell calls (`block_until_ms` 600,000) | `Read 737081.txt running` at **10:32:21**, never completed | steady ~30/min, last lookup **10:32:14** |
| 2 | 17430 | 10:56:07 – 11:09:23 (796 s) | **SIGKILL** | **0** | Grep `completed` at **11:01:21**; the next model step never came | lookups until 11:01:20, then silent until death at 11:09:23 |
| 3 | 75820 | 11:10:57 – 11:23:52 (775 s) | SIGTERM at 11:23:50 → **exit 143 in 1.8 s** (owner terminated it, pending findings) | 0. Used `sleep 540; scripts/ci-status.sh …` in a foreground Shell instead of a watcher | `Shell running` at 11:19:44 (that sleep) | normal until exit. Footprint at 11:14: 627 MB, of which 274 MB compressed |

**Comparison with #1144:**

- **Same signature.**
  - Run 1 froze **within 33 s of 16808**, in the same place: inside AwaitShell's internal Read of a large, growing
    background-terminal file.
  - The event loop stopped abruptly, and the process needed SIGKILL.
  - Same Cursor build (`2026.12.04-3564be9`), same model.
- **Not the same "root cause" as the post-mortem tells it.**
  - Run 1 ran no build. Its background command was a CI watcher.
  - It did 201 polls (37 MB), not 3,646 (257 MB).
  - Run 2 froze **with no polling at all**, five minutes after a resume. It happened right after a Grep result
    (`context: 30, head_limit: 120`), between the tool result and the next model turn. Critical VM pressure ran
    10:54–11:09, matching that process's life, and 16808 was already dead.
- **Conclusion:** one failure mode inside cursor-agent, triggered (or at least made likely) by host memory pressure,
  and **not caused by read-polling volume**. Its conversation is larger: chat store 19 MB (1,749 blobs, max 218 KB),
  versus 4 MB for #1144. Whether resuming a large conversation contributes is an open question.
- **Memory:** no measurement exists for 74771 or 17430. "Huge memory" is the operator's report. The 10:54–11:09
  pressure window coinciding with 17430's life is consistent with it.

## Practical guidance: running Cursor GLM agents until a fix lands

For orchestrators restarting work under cursor-cli and GLM:

1. **Never wait inside Cursor on a long or chatty background command.** Avoid `AwaitShell` with long
   `block_until_ms` on a terminal whose output keeps growing. Both first-run freezes happened inside that poll path,
   and each internal poll re-reads the whole file and fires every hook.
2. **Wait in bash, not in node.** Start the long command detached, writing to a log file that is *not* the Cursor
   terminal. Then wait with a bounded foreground `Shell` call that sleeps inside the shell and prints only a tail:

   ```bash
   # start (one Shell call; returns at once)
   nohup ./test -p <pkg> > tmp/run-<pkg>.log 2>&1 & echo $! > tmp/run-<pkg>.pid
   # wait (repeat as needed; each call ≤ ~9 min, prints ≤ 40 lines)
   P=$(cat tmp/run-<pkg>.pid); timeout 540 bash -c "while kill -0 $P 2>/dev/null; do sleep 20; done"; \
     kill -0 $P 2>/dev/null && echo STILL-RUNNING || echo DONE; tail -n 40 tmp/run-<pkg>.log
   ```

   For CI, use **one-shot** reads on a sleep cadence: `sleep 540; scripts/ci-status.sh <PR> | tail -n 30`. **Never**
   run `ci-status.sh --watch` as a Cursor background shell: it reprints the whole table every 10 s, and that is what
   grew `737081.txt` to 342 KB.
3. **Keep every command's output small.** Pipe through `tail -n 40`, or `grep` for the verdict lines. A big Cursor
   terminal file is what the internal poll re-reads.
4. **One GLM session per host while memory is tight**, and no local builds in it while another session holds the
   build slot. Both sessions froze together, under host-wide pressure.
5. **Watch the footprint, not RSS**, and kill early. Every few minutes run:
   `top -l 1 -pid <pid> -stats pid,mem,cmprs,state` (read-only). Above about 8 GB, or after more than 5 minutes with
   no new activity record while status is `ExecutingTool`, treat the session as frozen.
6. **When frozen, capture first, then SIGKILL.** SIGTERM will not work once the event loop is stuck:

   ```bash
   P=<pid>; D=~/.tddy/sessions/<session>/forensics; mkdir -p $D
   ps -o pid,stat,wchan,rss,etime -p $P > $D/ps.txt; footprint $P > $D/footprint.txt 2>&1
   vmmap --summary $P > $D/vmmap.txt 2>&1; sample $P 3 -file $D/sample.txt
   ```

   Then use Terminate. If the process has not exited within 30 s, use the UI or Activity Monitor force-quit
   (SIGKILL), or `SignalSession` with `SIGKILL`. Resuming afterwards is safe: the chat resumes.
7. **Optional A/B test.** Run one session on the previous cursor-agent build (`2026.12.02-5c6ebdc`, still under
   `~/.local/share/cursor-agent/versions/`) to see whether the freeze is new in `2026.12.04`. This is the operator's
   call.

## Evidence index

- Daemon log `~/.tddy/logs/daemon`: lines 226286 (spawn 16808), 334907 (spawn 74771), 371353/371375 (57351 SIGTERM →
  143 in 2.4 s), 375024/375893/376170 (SIGTERM ×3 to 16808), 376308/376313 (both SIGKILLed), 380362 (17430), 387569
  (17430 SIGKILLed), 388593 (75820), 394095/394107 (75820 SIGTERM → 143).
- `~/.tddy/sessions/01a24982…/agent-activity.jsonl`: 7,739 records, 121 call ids. `~/.tddy/sessions/01a24a3f…/agent-activity.jsonl`:
  1,090 records.
- Cursor transcripts: `~/.cursor/projects/*feature-bounds-metrics-tools/agent-transcripts/4221fa38…jsonl` (129 lines,
  20 AwaitShell calls) and `~/.cursor/projects/*fix-terminal-claim-retry/agent-transcripts/5925c5df…jsonl` (202 lines).
- Cursor terminal files: `371143–371149.txt` and `737081.txt`. Their `running_for_ms` headers fix the stop times.
- Hooks: `<worktree>/.cursor/hooks.json` (tddy) and `~/.cursor/hooks.json` (user level, about 10 commands per
  pre/post pair).
- Unified log: mDNSResponder per-pid lookups (liveness), `system vm pressure critical` events, runningboardd
  "will not be managed" for the node processes.
- `/Library/Logs/DiagnosticReports/JetsamEvent-2026-12-06-052632.ips` (chronic pressure before the sessions).
- `vm_stat`, `sysctl vm.swapusage` (11:14), and `top` footprints of 43003 and 75820.
- Bundled node `v26.13.1`, `heap_size_limit` 4.09 GiB. Launcher: `~/.local/share/cursor-agent/versions/2026.12.04-3564be9/cursor-agent`.

## Open questions

- What the frozen processes were doing: JS loop, native addon, worker, or VM wait. Answerable only with a `sample`
  next time.
- Whether `2026.12.04-3564be9` introduced it.
- Whether resuming a large conversation (19 MB store) is a trigger.
- Which of 16808 and 74771 showed ~50 GB, or both.
