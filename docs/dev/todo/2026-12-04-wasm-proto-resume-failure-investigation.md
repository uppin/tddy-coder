# 2026-12-04 — A Coder-target resume takes six minutes of sequential `coder ssh` calls (wasm-proto)

**Category:** Future enhancement — investigation findings, no code changed
**Source:** `investigate/wasm-proto-resume-failure` — an orchestrator reported that it "failed to
resume" its `wasm-proto` child session.
**Decision (operator, 2026-12-04):** a Coder-target resume must be optimized into **a single remote
call**.

Related, still open: [Coder-target resume shows no progress](2026-11-22-coder-target-resume-shows-no-progress.md),
[a Coder one-shot that never connects reports a timeout](2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md).

## The sessions

| Role | Session | Where |
|---|---|---|
| Orchestrator (project home) | `01a23ca9-2785-7581-8818-451ed704614b` | this host (LT-R1VXTH2V6H) |
| Second project home that also tried | `01a228ef-53b9-71b2-93ec-84c19f8cd71a` | this host |
| Child "wasm-proto stack orchestration (resume)" | `01a23cac-c594-7470-99a0-3e485a47afe4` | claude-cli, **Coder target `mantasi/remote-big`**, worktree `/home/coder/.tddy/repos/solidcraft-web/.worktrees/01a23cac-…`, not tmux, not split |

The child was stopped by the daemon restarts that afternoon (daemon logs rotate at 14:50, 17:27,
17:30 and 17:41 local time). All times below are local (UTC+2).

## Short answer

**The orchestrator's resume did not fail.** `ResumeSession` from `01a23ca9` started at 17:55:12
and returned `{"outcome":"resumed","echo_seen":true}` at 18:01:18, after **6 min 06 s**. Claude
Code's MCP client stops waiting on a tool after 120 s and moves it to the background
(`…is still running after 120s. It was moved to the background as task k7eltoxqd…`). The
orchestrator reported that as "hasn't finished resuming", and it was read as a failure.

**The time went on about 17 sequential one-shot `coder ssh` processes.** Each paid the CLI's
connection set-up, about 7 s on a healthy day and about 20 s that afternoon, before any command ran.
It finished with a 60 s wait for the remote agent to start. Nothing in the resume path batches,
reuses a connection or runs calls concurrently.

Two earlier attempts **did** fail. Both came from the other project home, `01a228ef`, and the
evidence points to the network (VPN), not to tddy:

| # | Caller | Started | Ended | Result |
|---|---|---|---|---|
| 1 | `01a228ef` | 17:45:57.6 | 17:46:17.4 (20 s) | `cannot resume: coder target mantasi/remote-big is unreachable: … dial tcp: lookup coder.ireland-devex.wixprod.net: no such host` |
| 2 | `01a228ef` | 17:48:46.8 | 17:52:36 (3 min 50 s) | `cannot resume: coder target mantasi/remote-big: \`umask 077; mkdir -p '…/.worktrees/01a23cac-…/.tddy' && cat > '…\` gave no answer within 60s; the command was stopped` |
| 3 | `01a23ca9` | 17:55:12.0 | 18:01:18.9 (6 min 06 s) | `resumed`, `echo_seen: true` |

The failing step in each attempt:

- **Attempt 1** failed on the host route. `coder ssh` could not resolve the deployment's DNS name.
  Between 17:44 and 17:46 the daemon logged 86 `no such host` lines for `remote-big` and none after
  that.
- **Attempt 2** failed on a slot-file write (step 8c, 8d or 11 below). One `write_file` got no answer
  within the 60 s default deadline. At 17:50 the same target also gave `TLS handshake timeout` and
  60 s no-answer timeouts to the worktree-stats poller.
- **Attempt 3** had no failing step. It was slow, as shown in the timeline below.

The lookup, worktree, permission and agent-spawn steps did not fail in any attempt. The agent's own
conversation resume didn't either: claude's conversation is the daemon session id, so no remote
lookup happens.

## Timeline of attempt 3 (the one that worked)

Steps come from reading the code (`resume.rs` `resume_cli_harness`, then
`resume_cli_harness_session` and `launch_on_target`). The boundaries are the only INFO/WARN lines
the daemon writes.

| Daemon log line | Time | Δ | Steps in this window (one `coder ssh` each, sequential, 60 s deadline unless noted) |
|---|---|---|---|
| `resume_guard] resuming claude-cli session 01a23cac… (target host: none)` | 17:55:12.193 | — | claim the main launch; split wiring (none); resume token (local) |
| — | | **62 s** | **1** probe the agent: `command -v claude` (login shell)<br>**2** `git -C <wt> remote get-url origin`<br>**3a** `ssh -G <git host>`<br>**3b** `ssh-keygen -y -P ''` over the identity files<br>(3c `ssh-add -l` and 3d agent-socket symlink only when a key needs an agent) |
| `connection_service] session 01a23cac… starts without an account identity…` | 17:56:14.271 | | `session_identity` (local, synchronous) |
| — | | **4 min 04 s** | `resumed_session_wiring` and `resumed_or_adopted_conversation` (no remote call for claude)<br>**8a** exclude `/.tddy/hooks/` and read any legacy `settings.local.json`<br>**8c** `write_file` `.tddy/hooks/<sid>/claude-settings.json` (+1 when there is an MCP config)<br>**8d** exclude `/.tddy/session.json`, then `write_file` the session pointer<br>**9a** exclude `hooks.log` / `answers/`, then check whether the log exists<br>**10** `mkdir -p .tddy/agents && rm -f <pid file>`<br>**11** `write_file` `.tddy/agent-system-prompt.md`<br>**12a–c** folder trust: `$HOME`, read `~/.claude.json`, read `<wt>/.mcp.json` (30 s each)<br>**13** start the interactive `coder ssh … claude --resume <sid>` in a local PTY |
| `claude_cli_session] spawn_tool: registered session=01a23cac… pid=85934` | 18:00:18.223 | | logged once the local PTY is up, before anything checks that the agent started |
| — | | **60.5 s** | **14** poll `cat <pid file>` until the remote shell has written it (bounded by `remote_agent_start_timeout`, 60 s)<br>**15** `kill -0 <pid>` (the 500 ms startup window; on Coder the first probe settles it)<br>**16** record the owner: move the pid into `session.json` |
| `log_follower] following the hook log …/.tddy/hooks.log on coder target mantasi/remote-big from byte 306788` | 18:01:18.709 | | **17** hook-log follower spawned in the background (long-lived `tail`, no deadline) |
| `resume_guard] resumed claude-cli session 01a23cac… (target host: none, pid 85934)` | 18:01:18.735 | | metadata written |
| orchestrator's `tool-calls.jsonl` records the result | 18:01:18.926 | | then the message is pasted into the terminal (`echo_seen: true`) |
| child's first tool calls in `agent-activity.jsonl` | 18:02:00 | | the agent is working (its terminal at 18:01:37 already shows two stage drivers running) |

**Where the time went:**

- **62 s for 4–6 calls**, about 10–15 s each.
- **244 s for about 11 calls**, about 22 s each.
- **60 s for the start check.** Step 14 ran within about 0.5 s of its 60 s bound, so this resume
  came close to failing with `AgentNeverStarted`.

The baseline cost of one call comes from the session's own start on 2026-12-03. Starts record every
remote call (`GetSessionStart.remote_calls`), and that start made 25 sequential calls totalling
**202 s**. Leaving out the clone, every call took 5.2–11.5 s, including trivial ones: `test -d`
7.1 s, `kill -0` 7.1 s, `printf "$HOME"` 6.6 s, and each `umask 077; mkdir -p … && cat >` write
6.1–7.5 s. This cost is the `coder ssh` CLI connecting (API lookup of the workspace, then the
tailnet/DERP connection), not the commands.

On 2026-12-04 each call cost about 3× that baseline. Probable reasons, from the same log:

- The network was still recovering from the DNS outage, with `TLS handshake timeout` at 17:50.
- The worktree-stats poller was opening its own `coder ssh` processes to the same workspace at the
  same time. It polls about ten worktrees on `remote-big` with `git branch --show-current`, `df` and
  `du`, and some of those hit the 60 s deadline at 17:55:23 and 17:55:32, while attempt 3 was in
  flight.

## Root cause

A Coder-target resume makes about **17 one-shot `coder ssh` calls one after another**, plus one
interactive one. Every call starts a new `coder ssh` process (`tddy-remote-shell/src/coder.rs`
`CoderShell::command`, `exec_observed`), and every `write_file` is one more call
(`tddy-remote-shell/src/lib.rs` default `write_file`).

Connection set-up dominates: about 7 s per call when healthy, about 20 s when the network or the
workspace is degraded. With no retries and a 60 s deadline per call, the same structure turns a
degraded network into either a failed resume (attempt 2) or a six-minute one (attempt 3).

Most of these calls repeat work the start already did and whose result has not changed:

- the git exclude entries,
- the unchanged hooks settings, system prompt and pointer files,
- the folder trust in `~/.claude.json`,
- the agent probe.

**Fix direction (operator's decision):** run the whole resume as **one remote call**:

- one `coder ssh` running a single script, with the files to place carried on stdin,
- the agent started at the end of the script (or its pid reported back) under the same connection,
- each step's outcome reported back as a marker line, so a failure still names the step.

At about 7 s per connection this brings a healthy resume from about 2 min to about 10 s, and it
removes the 60 s per-file failure points.

## Missing visibility

1. **A resume records no remote calls.** A start exposes `remote_calls` with durations through
   `GetSessionStart`; `ResumeSession` returns nothing like it and has no progress stream. The
   per-call timing line `one-shot … finished after …` (`tddy-remote-shell/src/coder/one_shot.rs:237`)
   is `log::debug!`, so the INFO daemon log shows nothing between `resuming` and `resumed`. This
   investigation had to rebuild the steps from code. See
   [2026-11-22-coder-target-resume-shows-no-progress](2026-11-22-coder-target-resume-shows-no-progress.md).
2. **A failed resume is not logged by the daemon.** The errors of attempts 1 and 2 appear only in
   the *caller's* `tool-calls.jsonl` and `agent-activity.jsonl` (`01a228ef`). The daemon log has a
   `resuming` line for each and then nothing, so from the daemon's side they look like hangs.
3. **A web Resume refused by the launch claim leaves no trace.** A web `ResumeSession` RPC was
   dispatched at 17:52:24, while attempt 2 still held the claim, and no `resuming` line follows it.
   It was most likely refused with `already being resumed` (an inference: the refusal is not logged).
4. **The orchestrator's `tool-calls.jsonl` records a call only when it completes.** In-flight
   `ResumeSession` calls (6 min here) are invisible there.
5. **`target host: none` for every Coder session.** `remote_host_of` → `target_config_host`
   (`tddy-agent-launch/src/remote_agent_launch/target.rs:51-58`) returns `None` for
   `SessionTarget::Coder`. Both resume log lines therefore say `target host: none` for a session that
   runs on `mantasi/remote-big`, which reads as "runs locally".
6. **The `pid` in `spawn_tool: registered` and in `resumed … pid 85934` is the local `coder ssh`
   client's pid,** not the agent's on the target.

## Possible bugs

1. **The 60 s `remote_agent_start_timeout` is too tight for a degraded target.** Step 14 finished
   about 0.5 s inside it. The start check runs `cat <pid file>` one call at a time, and each poll
   pays a whole connection, so a target where one call takes 20 s gets about three polls.
2. **`spawn_tool: registered` is logged before the agent is known to have started**
   (`tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs:452`).
3. **The git-key check reads `origin` even when the operator's agent is forwarded**
   (`target_start_agent.rs:145`). The forwarding check only comes after it
   (`target_key_passphrase.rs:271`), so a forwarded session pays one wasted call.
4. **The worktree-stats poller does not back off from an unreachable or slow target.** It logged
   531 `target_worktree_stats` warnings in about 20 minutes, and its `coder ssh` processes compete
   with a resume for the same workspace. It also probes stopped workspaces (`mantasi/remote-dev`,
   `mantasi/bazel`: 393 `workspace must be started` / `version mismatch` errors) on every tick.
5. **`session_reach` checks a target worktree on the local filesystem.** At 18:00:48 it logged
   `could not open the room of session 01a23cac…: worktree Some("/home/coder/…") does not exist`, so
   the LiveKit room of a Coder-target session is not opened.
6. **The hook-log follower's stream ends every ~16 s.** After the resume it logged
   `stopped streaming at byte 306788: end of stream` and a reopen at 18:01:35 and again at 18:01:51.
   Every reopen is a new OpenSSH + `coder ssh --stdio` connection.
7. **The `ResumeSession` agent tool blocks for the whole resume, then up to 60 s more** for the
   terminal to draw (`tddy-daemon-rpc/src/exec_tool/project_home/turn.rs`,
   `RESUMED_TERMINAL_READY_TIMEOUT`). A Coder resume always outlives Claude Code's 120 s MCP
   foreground limit. A resume that returns a handle, like `StartSession` / `GetSessionStart` do,
   would let an orchestrator tell "in flight" from "failed".

## Evidence

- `~/.tddy/sessions/01a23ca9-…/tool-calls.jsonl` line 13 (`ResumeSession`, result `resumed`, created
  18:01:18.926); `agent-activity.jsonl` lines 31–32 (start 17:55:12.008; the MCP "still running
  after 120s" result at 17:57:12.520).
- `~/.tddy/sessions/01a228ef-…/tool-calls.jsonl` lines 49–50 and `agent-activity.jsonl` (the two
  failed attempts, with the error text quoted above).
- `~/.tddy/sessions/01a23cac-…/.session.yaml` (`target: kind: coder, owner: mantasi, workspace:
  remote-big`, `pid: 85934`).
- `~/.tddy/logs/daemon`: the lines quoted in the timeline; `no such host` for `remote-big` 17:44–17:46;
  `TLS handshake timeout` at 17:50; `gave no answer within 60s` from the stats poller at 17:50,
  17:52 and 17:55.
- `GetSessionStart` of `start-1796314278559-87091-18` (2026-12-03): 25 `remote_calls`, 202 076 ms.

**Why deferred:** this branch is an investigation and changes no code. The one-call resume needs
the remote launch steps (`start_steps.rs`, `slot_files_over_shell.rs`, `remote_agent_launch.rs`,
`target_trust.rs`, `target_git_key.rs`, `remote_hook_follower.rs`) reshaped into one script with
per-step markers, plus a contract test against `tddy-remote-shell`'s recorded shell that counts
calls per resume.
