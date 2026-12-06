# 2026-12-06 — Session 01a24c01 lost its terminal and will not resume while its Coder target is unreachable

**Category:** Incident investigation (Coder-target session lifecycle)
**Source:** Operator report: session `01a24c01-793b-7ab2-994c-f85e4936fe2a` ("gRPC to IPC bridge
plan", project KiCad, claude-cli on Coder workspace `mantasi/remote-big`, tmux session
`tddy-01a24c01-793b-7ab2-994c-f85e4936fe2a`) was terminated, and Resume now fails.

Everything below was read from the Desktop-hosted daemon's log (`~/.tddy/logs/daemon`), the session
directory (`~/.tddy/sessions/01a24c01-…`) and the orchestrator sessions' activity logs. Nothing was
resumed, modified or deleted. The target was **not** inspected: it was unreachable for the whole
investigation (see below). The `hook_token` in `.session.yaml` is not reproduced here.

> **Time zones.** The daemon log uses local time (EET, UTC+2). `.session.yaml`, the activity log and
> the tmux status line use UTC. The timeline is in **UTC**, with the raw log time in brackets.

## Summary

1. **Nothing terminated the session.** No signal, no jetsam kill, no daemon restart and no
   `TerminateSession` reached it. The agent runs on the Coder workspace inside tmux. The process the
   daemon tracks on the Mac is only the **`coder ssh … tmux attach` client**. That client exited with
   **code 1** twice, each time because the Coder SSH channel dropped:
   - **17:13:17**: a drop **1.8 s after the operator force-quit a memory-hungry `node` process in
     Activity Monitor** (see *The force-quit* below). The daemon re-attached 15 s later, and the
     agent kept working.
   - **17:44:29**: the drop that stuck (`error: run command: wait: remote command exited without
     exit status or exit signal`). From **17:43** the Mac lost every Coder workspace (`remote-big`,
     `remote-dev`, `bazel`). At 18:04 a DNS lookup of the Coder server
     (`coder.ireland-devex.wixprod.net`) was still timing out, which points to the network, VPN or
     DNS. The daemon could not ask whether the tmux session was alive, so it **kept** the session
     but registered no main terminal. With no main terminal, listings show the session as not
     running, and that is what looks like "terminated".
2. **Resume fails because the target cannot be reached.** It does not fail on a missing worktree,
   a stale pid, a corrupt record or a missing conversation id. All three Resume attempts (17:48:30,
   17:52:49, 17:55:51) got past the resume claim and then reached the target. The first call on the
   target is the agent probe (`command -v claude` through the login shell), and it cannot answer: the
   transport gives up after 60 s, and the probe returns `UNAVAILABLE`. The daemon does **not log** a
   failed resume's status, so the exact text the operator saw is not on disk.
3. **Today's other suspects are not involved.**
   - **Mac freezes / SIGKILL:** the force-quit lines up with the **first** drop, which recovered on
     its own. It did not kill the client directly: the client exited with code 1, not a signal, and
     the node process was not its ancestor. Nothing was force-quit near the second drop, the one
     that left the session down. The one `Killed: 9` in the daemon log today belongs to a different
     session (`01a24c46…`, 17:27).
   - **Daemon restart:** the Desktop daemon has one start in today's log, at 12:22:40 UTC, and ran
     without a restart past 18:02 UTC. The session was created afterwards, at 15:38–15:43. A restart
     around 15:00 UTC, if there was one, was not this daemon.
   - **StartSession worktree removal (fixed in #1170):** the only `remove_worktree_under_repo`
     today is a tddy-coder worktree on the Mac (17:04). The agent used its target worktree normally
     until 17:43. Whether the worktree still exists cannot be checked until the target answers again.

## Timeline (UTC)

| UTC | Event | Evidence |
|---|---|---|
| 15:38:14 | The orchestrator `01a24b52…` starts the session (branch `grpc-server`, `new_branch_from_base`) on `mantasi/remote-big` | `changeset.yaml` `state.updated_at`; `[17:38:14] write_changeset_atomic` |
| 15:43:15 | The main client is spawned on the Mac, pid 28276 | `[17:43:15] spawn_tool: registered session=01a24c01… terminal=main kind=claude-cli pid=28276` |
| 15:43:47 | The session starts, and the daemon follows the hook log on the target | `[17:43:47] started claude-cli session 01a24c01… pid=28276 worktree=/home/coder/.tddy/repos/KiCad/.worktrees/01a24c01…` |
| 15:44:52 → | Every ConnectSession warns that the worktree "does not exist". This is a side defect: it checks the target path on the Mac's disk (see F5) | `session_reach: could not open the room of session 01a24c01…: worktree Some("/home/coder/…") does not exist` |
| 15:43–17:43 | The agent works steadily: KiCad IPC research, docker probes, then cutting the kibridge PR stack | `agent-activity.jsonl`, 152 tool calls |
| 17:13:12–15.6 | The operator force-quits a memory-hungry `node` (`~/.nvm/versions/node/v20.19.5/bin/node`) in Activity Monitor | unified log: `Activity Monitor … (AppKit) sendAction:` at 19:13:12.41 and 19:13:15.66 |
| 17:13:15.7–16.2 | Two nvm `node` processes exit: pid 58251 (started 16:57:25) and pid 62258 | `DNSServiceCreateConnection STOP PID[58251](node)`; `[anon<node>(501):62258] termination reported by proc_exit`; `loginwindow … appDeath … bundle path: /Users/mantasi/.nvm/versions/node/v20.19.5/bin/node` |
| **17:13:17** | **First client drop**, 1.2 s after the node died. The `coder ssh` attach exits after 5401.7 s; no other Coder connection fails at that moment | `[19:13:17] main exited: session=01a24c01… pid=28276 outcome=exit code 1 ran=5401.7s` |
| 17:13:32 | Recovered: the client re-attaches as pid 73989, and the agent was still running in tmux | `[19:13:32] re-attach of 01a24c01… finished: Reattached` / `its client exited and its agent still runs in tmux session "tddy-01a24c01-…" on the target: its followers keep reading` |
| 17:22 | The hook-log follower starts seeing short stream ends and reopens; the transport is flaky | `[19:22:21] the hook log … stopped streaming at byte 763724: end of stream` |
| 17:43:09 | The agent's last tool call starts and never completes: `gh stack add pr-3-kibridge …; git add … && git commit …; git push …` | `agent-activity.jsonl`, status `running` |
| ~17:43 | **Every Coder workspace stops answering.** `remote-big`, `remote-dev` and `bazel` commands all time out after 60 s | `[19:43:12] … df -Pk '/home/coder/…/01a24c01…' gave no answer within`; dozens of `target_worktree_stats … gave no answer within 60s` |
| 17:43 | The tmux status line in the last terminal frame reads `17:43 06-Dec-26` (target clock, UTC) | `terminals/main.capture` |
| **17:44:29** | **Second client drop.** | `[19:44:29] main exited: session=01a24c01… pid=73989 outcome=exit code 1 ran=1857.2s` |
| 17:44:29 | The client's last output | `main.capture`: `Encountered an error running "coder ssh" … error: run command: wait: remote command exited without exit status or exit signal` |
| 17:45:30 | The liveness probe cannot answer, so the session is kept | `[19:45:30] could not tell whether a main terminal's agent is still running at the tmux on the target of session 01a24c01…, so its session is kept: coder target mantasi/remote-big: \`… tmux has-session -t '=tddy-01a24c01-…'\` gave no answer within 60s; the command was stopped` |
| 17:48:30 | **Resume #1** | `[19:48:30] engine dispatch … ResumeSession` / `resuming claude-cli session 01a24c01… (target host: none)` |
| 17:49:26 | A lazy re-attach (the UI opening the terminal) is skipped | `re-attach of 01a24c01… finished: skipped, its target could not be reached: … tmux has-session … gave no answer within 60s` |
| 17:52:49 | **Resume #2.** The claim was free again, so #1 had already ended without logging anything | `[19:52:49] resuming claude-cli session 01a24c01… (target host: none)` |
| 17:55:51 | **Resume #3.** Same outcome | `[19:55:51] resuming …`; re-attach skipped at 19:56:50 |
| 18:04 | The Coder server's name still does not resolve from the Mac | `coder list` → `dial tcp: lookup coder.ireland-devex.wixprod.net: i/o timeout` |

No `resumed claude-cli session … (pid …)` line appears after any of the three attempts. No
`TerminateSession`, `DeleteSession` or signal outcome exists for this session anywhere in the log.

## Root causes

### R1 — The Mac lost the Coder network path, so the attach client died

The session's state on disk is consistent and healthy:

- `.session.yaml` still says `status: active` and records `tmux_session`, `target`, `repo_path` and
  `owner_subject`.
- `usage-context.json` records the conversation id (the session id).

The daemon did what it was designed to do. A dropped client whose tmux liveness cannot be told is
treated as `MainExit::ClientOnly`, and the session is kept
(`packages/tddy-cli-sessions/src/cli_session_manager/tmux_reattach.rs`, "could not tell whether …
so its session is kept"). The agent may still be running in tmux on `remote-big`: it was busy in a
tool call at 17:43:09, and nothing on the Mac could have killed it. That cannot be confirmed until
the target answers.

### The force-quit and the 17:13 drop

The operator remembered force-quitting a `node` process that was eating memory, and seeing this
session quit at the same moment. The macOS unified log confirms the timing. Activity Monitor
records two button actions, at 19:13:12.41 and 19:13:15.66 local, which match selecting the stop
button and confirming "Force Quit". Two nvm `node` processes exit by 19:13:16.2, and the session's
client exits at 19:13:17.4.

The kill did not take the client down directly:

- **Different process tree.** The client (pid 28276) was started by the daemon at 15:43, before
  either node process existed (58251 started at 16:57). Killing a non-ancestor sends nothing to the
  client.
- **Different exit.** A killed client would show `terminated by signal Killed: 9`. This one exited
  with code 1, which is `coder ssh`'s exit on a lost channel.
- **Not the daemon's process.** The daemon did not start either node; the nvm node processes
  running now are qape-hq Nx daemons and MCP servers.

The likely link is memory pressure. Swap stood at 11.0 of 12 GiB used when checked afterwards
(`vm.swapusage`). A Mac paging that hard can stall `coder ssh` long enough for the remote side to
drop the channel, and the client only reports it once the memory comes back. This is unproven: the
log shows no kernel memorystatus event, and Activity Monitor kept its 5-second refresh, so there was
no full freeze. Either way, this drop recovered by itself 15 s later.

No Activity Monitor action and no node exit appear between 19:38:25 and 19:47:49 local, so the
**second** drop (17:44 UTC), the one that left the session down, is the network loss and not the
force-quit.

### R2 — Resume needs the target, and refuses with UNAVAILABLE after 60 s per call

The path is `LaunchSessions::resume_cli_harness`
(`packages/tddy-agent-launch/src/opencode_cli_spawn/resume.rs`):

1. `claim_the_main_launch` succeeds, because no main terminal is registered.
2. `log_resuming` prints `(target host: none)` for a Coder target, which is misleading (F6).
3. `resumed_target_shell` resolves the Coder shell. This step is local and succeeds.
4. `agent_to_launch` → `require_the_agent_on_the_target` → `probe_agent_on_target` runs
   `cd '.' && exec "${SHELL:-/bin/sh}" -lc 'command -v claude'` through `coder ssh`. With the Coder
   server unresolvable, the `tddy-remote-shell` exec gives up after 60 s
   (`RemoteShellError` → "`<address>`: \`<command>\` gave no answer within 60s; the command was
   stopped"). `tab_launch_status` maps a shell error to **`Status::unavailable`**.

So the operator most likely saw:
`UNAVAILABLE: coder target mantasi/remote-big: \`… command -v 'claude' …\` gave no answer within
60s; the command was stopped`.
That is inferred from the code and the timing, because the status itself is never logged (F1).
Later steps (`settle_the_resumed_git_key_on_the_target`, the launch, the tmux probe) would each hit
the same wall.

Resume cannot succeed until the Mac can reach `coder.ireland-devex.wixprod.net` again.

## Side findings

- **Coder CLI version skew.** The local CLI is v2.33.5 and the server runs v2.38.11. The daemon
  reports `remote-dev`/`bazel` as `is unreachable: version mismatch …`, but their stderr's real
  error is `workspace must be started`. The CLI prints the mismatch line first, and the daemon labels
  the failure with it. This did not cause the incident (`remote-big` worked until 17:43), but it
  hides the real reason in every "unreachable" message (F4).
- **The pid in `.session.yaml` is stale.** The record still holds 28276 (the first client). The
  re-attach registered 73989 but never rewrote the record. Listings do not read the recorded pid
  (`session_reader.rs`: "the recorded pid is never consulted"), so this is cosmetic.
- **No LiveKit room for target sessions.** `session_room` measures the target's worktree path on the
  Mac's filesystem, gets `Measurement::Gone` and refuses the room on every ConnectSession, from 15:44
  onwards, well before any outage (F5).

## Fix options

| # | Fix | Effect |
|---|---|---|
| F1 | Log a failed `ResumeSession` (and StartSession) status at WARN, with the session id, in the session lifecycle handler | The exact resume error would be in the daemon log; this investigation had to infer it |
| F2 | Pre-flight a target-session resume with **one** cheap reachability check (a short-timeout `coder` API ping, or a DNS resolve of the Coder URL) and fail fast with "Coder server `<url>` is unreachable from this host (DNS/VPN)" | Seconds instead of 60 s per click, and a message that names the network rather than a `command -v` |
| F3 | Show a kept session whose target is unreachable as **"disconnected (target unreachable)"**, not as stopped, and retry the lazy re-attach when the target answers again | The operator would not read a dropped transport as a termination. It would recover without a click once the network is back |
| F4 | When classifying a `coder` CLI failure, skip the `version mismatch` advisory line and report the next stderr line. Separately, upgrade the local `coder` CLI to match the server | `workspace must be started` and DNS errors stop being reported as "version mismatch" |
| F5 | `session_room` should measure a target session's worktree **through its target shell**, or open the room with an empty snapshot, instead of `Path::exists` on the Mac | Target sessions get their room, and the noise warning on every ConnectSession goes away |
| F6 | `remote_host_of` should describe a Coder target (`coder mantasi/remote-big`), not only an SSH config host | The resume log line names the target |
| F7 | Rewrite `.session.yaml` `pid` when a re-attach registers a new client | The record matches the live process |

F1 and F2 are the ones that would have made this incident self-explanatory.

## Safe manual recovery

Do these in order. Steps 1–3 are read-only.

1. **Restore the network path to Coder.** Reconnect the VPN, then check that the name resolves and
   the API answers:
   ```bash
   dscacheutil -q host -a name coder.ireland-devex.wixprod.net
   coder list            # remote-big should show as running
   ```
   If `remote-big` is stopped, start it (`coder start mantasi/remote-big`). That is the operator's
   call.
2. **Check whether the agent is still alive on the target:**
   ```bash
   coder ssh mantasi/remote-big -- tmux has-session -t '=tddy-01a24c01-793b-7ab2-994c-f85e4936fe2a'; echo $?
   coder ssh mantasi/remote-big -- test -d /home/coder/.tddy/repos/KiCad/.worktrees/01a24c01-793b-7ab2-994c-f85e4936fe2a; echo $?
   ```
3. **If tmux is alive (exit 0),** do **not** click Resume first. Open the session's terminal in the
   web UI or Desktop: the lazy re-attach (`re-attach of … finished: Reattached`) re-registers the
   main terminal and the hook-log follower. The agent's turn that was in flight at 17:43
   (`gh stack add pr-3-kibridge … git push`) continues from where it was, or has already finished.
4. **If tmux is gone but the worktree exists,** click Resume. With the target reachable, it
   relaunches `claude` there with `--resume` on the recorded conversation.
5. **If the worktree is gone,** Resume will fail on the launch. Recreate the worktree from branch
   `grpc-server` / `pr-*-kibridge` on the target before resuming.
6. After recovery, check what reached GitHub (`pr-1-kibridge`, `pr-2-kibridge`, `pr-3-kibridge` on
   the KiCad fork), because the last tool call was a push that may not have completed.
