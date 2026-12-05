# 2026-12-04 — An orchestrator terminated a session the operator was still chatting with

**Category:** Investigation — session lifecycle visibility
**Source:** qape-hq session `01a23fa1-8cc6-7e11-b052-89ba3b04427c` (worktree
`qape-hq/.worktrees/investigate-magicseed-google-tool-call`), ended abruptly on 2026-12-04 at 16:18 local time

## Verdict

**The project's orchestrator ended the session.** qape-hq's orchestrator, session
`01a21183-fa77-7bc3-a636-66038a85db2a`, called the project-home MCP tool `TerminateSession` on it.
The daemon sent SIGTERM to the agent (pid 27670), and `claude` exited with code **143**
(128 + SIGTERM) after running for 2,937 s.

Ruled out: an idle stop, an automation, a daemon or desktop restart (that was an earlier, separate
end; see below), OOM, an agent crash and a sandbox kill.

**Why the orchestrator did it.** The session had been started for work item `n23`, and its
PR #6422 had merged (`internal_status: merged`, `source: override` in the orchestrator's
`work-queue.yaml`). The operator then kept using the session directly, asking follow-ups ("let's
enable Cloud Vision", "what's on 'What should I migrate to…'"). The session stayed linked to the
orchestrator (`orchestrator_session_id` in its `changeset.yaml`), so every turn the operator drove
raised a `✅ … finished this turn` notification in the orchestrator's feed: four `Done` notifications
in three minutes (seq 3603–3612) and then one `WaitingForInput` (seq 3614).

The orchestrator was running a scheduled check on a different stack (#flamingo, with the brief
"Never ask the operator"). It read those notifications and concluded on its own:

> I terminated the Google failure-logging session. Its PR, #6422, had already merged, but it kept
> finishing a turn every few minutes and using tokens for nothing.

The role prompt allowed this. It says "Terminate and delete only what you started and are finished
with" (`packages/tddy-agent-launch/src/project_home_prompt.md:174`), and by that rule the session
qualified. Nothing the orchestrator can see told it that a person was driving those turns.

The operator resumed the session from the UI three minutes later (`ResumeSession` at 16:21:30, new
pid 3151).

## Timeline (local time, EET; evidence lines)

| Time | Event | Source |
|---|---|---|
| 14:33:45 | Tddy Desktop quits. `kill_all` cancels 10 sessions, including this one (pid 49914) | `logs/daemon.2026-12-04T14-50-12`: `kill_all: cancelling 10 task(s), 10 pid(s): [...]` |
| 14:33:58 | `main exited: session=01a23fa1… pid=49914 outcome=stopped by the daemon ran=16527.7s` | same |
| 14:50:12 | Desktop starts again | `logs/daemon`: `[tddy-desktop] hosting tddy-daemon from …` |
| 14:53:47 | The session is resumed by `resume_guard` (pid 27670) | `logs/daemon`: `resumed claude-cli session 01a23fa1… (target host: none, pid 27670)` |
| 16:13–16:16 | The operator's follow-up turns. The last tool call, an `Agent` hand-back, completes at 16:16:16 | session `agent-activity.jsonl`, `acp-transcript.jsonl` |
| 16:13:39–16:17:32 | Notifications seq 3603, 3606, 3609, 3612 (`Done`) and 3614 (`WaitingForInput`) for this session reach the orchestrator | orchestrator `tool-calls.jsonl`, `ReadProjectNotifications` cursor 3598 |
| 16:18:10 | The orchestrator reads those notifications during its #flamingo check | orchestrator `agent-activity.jsonl` |
| 16:18:18.606 | `exec_tools.ExecToolService/ExecuteTool` dispatched, with no tool name or caller in the log | `logs/daemon` line 18229 |
| 16:18:18.867 | `SignalSession: sending signal 15 to pid=27670 session=01a23fa1…` | `logs/daemon` line 18231 |
| 16:18:19 | `TerminateSession` returns `{"session_id":"01a23fa1…","signal":"SIGTERM"}` | orchestrator `tool-calls.jsonl` |
| 16:18:21.208 | `[WARN] main exited: session=01a23fa1… pid=27670 outcome=exit code 143 ran=2937.5s` | `logs/daemon` line 18245 |
| 16:21:30 | `session.SessionService/ResumeSession`, which resumes the session as pid 3151 | `logs/daemon` |

The session ended twice that day. The **14:33** end was a Tddy Desktop quit, which stopped every
session on the host. That quit was graceful, and the session came back on its own at 14:53. The
**16:18** end is the abrupt one, and only this session was stopped.

## Missing visibility

The cause could only be found by reading the *caller's* own session files (the orchestrator's
`tool-calls.jsonl` and transcript). Nothing on the daemon side, or in the terminated session's
record, says who stopped it or why.

1. **`SignalSession` does not log who asked.** `svc_signal_session.rs:103` logs the signal, pid and
   target, but not the caller (a UI Terminate, a project-home tool and which session called it, an
   automation's `stop_session`, or `stop_project_home_sessions`). `TerminateSession` reaches it
   through `ExecuteTool`, and that dispatch line (`tddy-rpc/src/server_engine.rs:171`) names neither
   the tool nor the calling session. The string `TerminateSession` appears 0 times in the daemon log.
2. **The exit is not tied to the request.** `main exited … outcome=exit code 143` is logged at WARN,
   the same as a crash (`main_exit.rs:45`). Nothing says the daemon itself had asked for that
   SIGTERM 2.3 s earlier. 143 is not decoded as "SIGTERM" either.
3. **The session's record says only `activity_status: Ended`.** `.session.yaml` keeps no
   `ended_at`, `ended_by` or `end_reason`. `SessionEndNotice` (`session_notification.rs:172`) carries
   `outcome` and `exit_code` only. A reader of the session (the UI, an orchestrator, a later
   investigation) cannot tell "terminated by orchestrator X: reason" from "the agent died".
4. **`TerminateSession` takes no reason.** Its arguments are only `session_id`
   (`project_home_terminate.rs:60`), so the orchestrator's "using tokens for nothing" lived only in
   its own chat. The operator learns nothing at the moment their session is killed: `Ended` raises
   no notification by design (`session_notifications.rs:267`).
5. **"Stopped by the daemon" means more than one thing.** `TaskStatus::Cancelled` becomes
   `stopped by the daemon` (`main_exit.rs:76`) whatever cancelled the task: a desktop quit's
   `kill_all`, a start check or a session split. The 14:33 end reads the same as any other cancel.
6. **A desktop quit does not log what started it.** `RunEvent::Exit` calls `stop_daemon` with no line
   about the trigger (`tddy-desktop/src-tauri/src/lib.rs:138`). Only the SIGTERM path logs one
   (`lib.rs:386`). The 14:33 quit has no "quit requested (menu / window closed / update)" line.
   The first sign of it is `kill_all: cancelling …`.
7. **Notifications don't say who drove a turn.** An orchestrator's `attention_required` items carry
   `agent: null` and a generic "finished this turn" text. They don't say whether the turn was
   prompted by the orchestrator, by the operator in the terminal, or by another session's message.
   That is the gap that misled the orchestrator here.

## Possible bugs

1. **An orchestrator can terminate a session a person is using.** `TerminateSession` has no guard
   for a session whose terminal an operator has typed into recently, or holds control of
   (`ClaimTerminalControl`). It also has no guard for a session whose last prompt did not come
   from the orchestrator. The orchestrator still owns the session after its work item is done,
   so the operator's follow-ups keep feeding the orchestrator's notification stream.
   *Mitigated in this PR:* the role prompt now tells the orchestrator to read the session's latest
   turns with `ReadSessionTranscript` before terminating it. If it finds prompts it did not send, or
   cannot tell, it leaves the session running and asks the operator. A prompt rule is advisory. The
   durable fix is a tool-side refusal (or a required `force`) when the operator has recently given
   input, plus a required `reason`.
2. **A merged work item keeps its session reporting to the orchestrator.** Once a node is `merged`,
   its session's turns still raise `attention_required` items for the orchestrator. They are noise
   to the orchestrator, and as seen here they can trigger the wrong action. Consider dropping a
   merged or closed node's session from `started_by_me` notifications, or marking that the
   operator has taken the session over.
3. **`kill_all` reports a clean exit before the exits are recorded.** At 14:33:48 it logged `all
   processes exited cleanly after cancel`. The `main exited` lines for 8 of those 10 sessions
   followed between 14:33:50 and 14:33:58, after which desktop logged `daemon children did not stop
   within 10s — quitting anyway`. The liveness probe is `kill(pid, 0)`
   (`terminals.rs`, `reap_or_kill`). It shows the processes are gone, but the exit watchers that
   record each end and announce `AgentEnd` were still running when the 10 s quit deadline cut them
   off. So a desktop quit may lose some sessions' end records. Not confirmed for this session: its
   `main exited` line did land, at 14:33:58.658.
4. **Activity records are dropped from the session room.** There were dozens of `could not
   broadcast an activity record: broadcast payload of N bytes exceeds the 8192 byte limit` warnings
   for this session (up to 49,882 bytes). Web viewers of the room miss those tool records live.
   This is unrelated to the termination, but it affects visibility of the same session.
5. **Re-attach log noise.** Each `GetTerminalHistory` logs `re-attach of 01a23fa1… finished:
   skipped, the session did not run in tmux`, 8 times in 200 ms at 16:18:21. That buries the lines
   that matter (`reattach_outcome.rs:103`).

## Suggested fixes, in order of value

1. **Log a stop request with its source, and join it to the exit.** At signal time, record a pending
   stop request in the session's state: who asked (UI peer, tool and caller session, automation
   id, shutdown), the signal and the reason. Log it at INFO. Then `main exited` reads, for example,
   `outcome=SIGTERM (exit code 143) requested by TerminateSession from session 01a21183…: "<reason>"`
   at INFO, not WARN. Carry the same fields in `SessionEndNotice` and `AgentEnd`.
2. **Persist the end reason** in `.session.yaml` (`ended_at`, `ended_by`, `end_reason`) and show it
   on the session row ("Terminated by orchestrator · 16:18 · reason").
3. **`TerminateSession` takes a required `reason`.** It is refused, unless `force` is set, when an
   operator has given the session input within the last N minutes or holds terminal control. A
   terminated session the operator was watching raises an operator notification with that reason.
4. **Say who drove a turn in a turn's notifications**: `driven_by: operator | orchestrator |
   session:<id> | automation:<id>`.
5. **Log the desktop quit trigger** (`ExitRequested` code / window close / menu quit) before
   `kill_all`, and word a shutdown cancel as `stopped by daemon shutdown`, not the generic
   `stopped by the daemon`.

## Where the evidence is

- `~/.tddy/logs/daemon` (since 14:50:12) and `~/.tddy/logs/daemon.2026-12-04T14-50-12` (before).
- `~/.tddy/sessions/01a23fa1-…/`: `.session.yaml` (`activity_status: Ended`, no reason),
  `changeset.yaml` (`orchestrator_session_id: 01a21183-…`), `agent-activity.jsonl`,
  `acp-transcript.jsonl`. `terminals/main.capture` held only its header.
- `~/.tddy/sessions/01a21183-…/`: `tool-calls.jsonl` (the `TerminateSession` call and the
  notifications it read), `agent-activity.jsonl`, `acp-transcript.jsonl` (its stated reason) and
  `work-queue.yaml` (node `n23`, PR #6422, `merged`).
