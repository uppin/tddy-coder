# 2026-12-07 — Ended Coder-target sessions show green after a daemon restart while the target is unreachable

**Category:** Known defect (investigation, no fix yet)
**Source:** investigation `investigate/closed-sessions-shown-active` — the operator's report that
many earlier-closed qape-hq sessions came back with a green dot after the Tddy Desktop daemon
restarted at 19:19:47 on 2026-12-07.

## What the operator saw

Under the qape-hq project, the sessions drawer showed many sessions that had ended earlier with a
green "active" dot again. Examples: "Grafana: Model Hound Panor…", "Auto-pilot: a Pilot agent
drive…", "Delete the chat's training pa…", "Page fetcher TLS fails on eve…", "SVG labels must draw
the su…", "Chat pictures show a loader…". One orchestrator, `01a21183-fa77-7…`, showed a yellow dot.

## Verdict: reported as active, not running

| Session | Title | Target | Local process | Last end evidence before the restart |
|---|---|---|---|---|
| `01a25130-9e1e…` | Grafana: Model Hound Panorama… | coder `mantasi/remote-big` | none (pid 85808 gone) | client exited 18:50:15 (`exit code 1`); re-attach "target could not be reached" 18:51:16 |
| `01a2512b-b4dc…` | Auto-pilot: a Pilot agent… | coder `remote-big` | none (69535 gone) | client exited 18:51:58; hold released past the grace 19:17:11 |
| `01a25120-578b…` | Delete the chat's training panel | coder `remote-big` | none (45421 gone) | client exited 18:53:17; hold released 19:18:33 |
| `01a24f03-e1b2…` | Page fetcher TLS fails… | coder `remote-big` | none (20032 gone) | client exited 10:15:55 |
| `01a24efe-8ba0…` | SVG labels must draw the subject | coder `remote-big` | none (90581 gone) | `stopped by the daemon` 19:19:37 (the restart) |
| `01a24ef9-8dd9…` | Chat pictures show a loader… | coder `remote-big` | none (86164 gone) | **agent confirmed ended 09:05:18: "tmux session … is gone"** |
| `01a21183-fa77…` | orchestrator (yellow) | local | **pid 76457, running** (resumed 19:22:25, `--resume 1b6667db…`) | genuinely live; yellow = needs-input |

- None of the six Coder sessions has a process on this Mac. Their `pid:` values are the local
  `coder ssh` tmux clients, and all of those clients are gone.
- Whether anything still runs on `remote-big` cannot be checked from here. `coder list` fails with
  `dial tcp: lookup coder.ireland-devex.wixprod.net: no such host`, and the daemon logged the same
  198 times after the restart.
- The agent of `01a24ef9` is certainly not running. Its detach watcher saw its tmux session gone at
  09:05:18 and cleaned it up.
- The other five lost their client when the network dropped. `main.capture` of `01a25130` ends with
  `coder ssh … remote command exited without exit status or exit signal`. Their remote agents may or
  may not have outlived that.
- No session was started by the daemon. There was no resume, no stack-child respawn and no
  automation. The only process spawned for these sessions after the restart was the orchestrator's
  own resume.
- **Nothing is consuming resources locally for the six.** The only live agents are the orchestrator
  `01a21183` (pid 76457) and the sessions working on this investigation.

The record does not distinguish them. All 471 `.session.yaml` files under `~/.tddy/sessions/` say
`status: active`, including sessions closed weeks ago, and no code outside tests ever writes another
value. The only writers of `status` are `tddy-changeset/src/session_metadata.rs:329` (create) and
`tddy-agent-launch/src/opencode_cli_spawn/resume.rs:508` (resume). None of the six carries a
`worktree-removed` close marker. No `CloseSession` on 2026-12-07 left a marker: the newest markers
are from 2026-12-06.

## Root cause

**The startup re-attach hands every unreachable Coder session to a detach watcher, and a watcher
counts as live. The drawer turns live into green.**

At 19:19:51, the vault holding the Coder account was still locked, so every Coder-target main was
"left as it was". The log line is:

```
19:19:51.372 [INFO] [tddy_session_lifecycle::connection_service::svc_reattach_live_tmux_tabs] left terminal main of session 01a25130-9e1e-7c80-ba91-9973c42d9130 as it was: its target could not be reached: the vault holding this session's Coder account is locked: unlock it and try again
```

That happened to 58 sessions, which is every Coder-target record on this daemon, live or long dead.
All 58 were released together, about 41 minutes later. The 900 s grace is counted in backoff time,
and each probe also waited for the `coder ssh` timeout:

```
20:00:47.801 [WARN] [tddy_daemon::claude_cli_session] detached session 01a25130-… has been unreachable past the grace at the tmux on the target of session 01a25130-…; releasing its hold without ending its agent
```

The code path:

1. `svc_reattach_live_tmux_tabs.rs:60` (`reattach_live_tmux_tabs`) walks every session directory
   from `session_ids_under` (`:98`). It has no check for the close marker and no check for an
   agent end recorded earlier.
2. A target main the probe cannot reach becomes `ReattachSkip::TargetUnreachable`.
   `target_chains.rs:120-146` (`leave_target`) then calls `watch_unreachable` (`:140`), which calls
   `cli_manager.watch_detached` (`tmux_reattach.rs:472`).
3. The watcher puts the session into `held`. `watched_sessions()` (`tmux_reattach.rs:64-72`)
   returns it, and `live_agent_sessions` adds it to the live set (`cli_session_manager/terminals.rs:165`).
4. `session_reader.rs:104` sets `is_active = live.contains(&metadata.session_id)`. ListSessions and
   the WatchSessions feed both use this reader.
5. In the web client, `sessionIndicator.ts:69` returns `"disconnected"` only when `!isActive`. Every
   other result is green or yellow (`SessionIndicatorDot.tsx:30-35`: `connected`/`working` →
   `bg-green-500`).

So a session whose agent the daemon **confirmed ended** that morning (`01a24ef9`, 09:05) was listed
as live for 41 minutes, because the only proof of its end lived in memory and died with the
restart. `detached_agent_ended` (`tmux_reattach.rs:239`) broadcasts an `AgentEnd`, and nothing
durable records it.

The same mechanism hid in the pre-restart minutes too. When a Coder client dies and the probe
cannot answer, `classify_ended_main` (`tmux_reattach.rs:392-414`) logs "so its session is kept",
returns `MainExit::ClientOnly`, and `pty_spawn.rs:343` holds the session through
`hold_detached_agent`. That is green until the grace runs out.

### Ruled out

- **#1176 (feed re-lists and replays).** The feed recomputes `is_active` from the live set at
  every listing, and the lag drain no longer replays stale events. It reported the live set
  correctly. The live set was wrong.
- **#1169 (manual refresh) and #1170 (worktree reuse).** Not involved.
- **app-debug (#1160–#1164).** Not involved.
- **Stack-child respawn, automations, the supervisor, watch wakers.** No start or resume was
  logged for the six sessions after the restart.
- **A restart default for `status`.** `status` plays no part in the dot. It is always `active` in
  the record anyway.
- **The orchestrator's yellow dot.** Correct: it runs and is waiting for input. Separately,
  `useSessionsDrawerSessionList.ts:85-92` paints an orchestrator active while any session it owns
  is active. That would have kept an ended orchestrator green while its unreachable children were
  held.

## What "closed" means, and what the record says after it

- **The drawer's ×** (`SessionDrawerCloseControl.tsx:39-51`) runs
  `useSessionCloses.requestClose`, which sends `PreviewCloseSession` and then the streaming
  `CloseSession` (`useSessionCloses.ts:134,150`). It does not use terminate, delete or hide.
- **On the daemon,** `close_task.rs:132-187` terminates every tab, checks that no tab survived,
  removes the worktree or clone, and writes the `worktree-removed` marker
  (`record_the_removal`, `close_task.rs:539-557`). The close never edits `.session.yaml`. "Closed"
  is therefore not a status but the presence of that marker. The list enrichment uses the marker
  for the bin icon (`session_list_enrichment.rs:396`), but liveness never reads it.
- **For a tmux-run Coder session with the target unreachable,** `end_main`
  (`close_tabs.rs:44-72`) fails because the tmux kill is refused. `stop_what_holds_the_worktree`
  (`close_tabs.rs:122`) then cancels the local client, and its exit goes through
  `classify_ended_main`, which cannot reach the remote and **holds the session live**. The close
  reports "a tab survived its termination" and skips the removal and the marker. The operator sees
  a close fail and the row stay green.
- An agent that ended on its own (`01a24ef9`) leaves no durable trace at all.

## Proposed fix (not written)

1. **Record the end durably.** Where a main's end is confirmed (`main_ended`, and
   `detached_agent_ended` at `tmux_reattach.rs:239`, i.e. `MainExit::AgentEnded`), write it to the
   session record, either `status: ended` (with `updated_at`) or an `agent-ended` marker beside
   `worktree-removed`. `resume.rs:508` already sets `status: active` again on resume, so the pair
   would make `status` mean something.
2. **The startup re-attach skips what is known to be over.** `reattach_live_tmux_tabs` /
   `session_ids_under` (`svc_reattach_live_tmux_tabs.rs:60,98`) and the lazy
   `reattach_when_recorded` should skip sessions carrying the end record or the `worktree-removed`
   marker. Today they re-probe and re-hold every Coder session ever made.
3. **Unreachable is not live.** A watcher holding a session *only because its target cannot be
   asked* (re-attach `TargetUnreachable`, or a `classify_ended_main` probe error) should not add it
   to `live_agent_sessions`. Expose the state as its own value instead: a list-entry field such as
   `reachability: unreachable`, rendered as a distinct grey or amber "unknown" dot. The watcher's
   `Ok(true)` re-hold (`tmux_reattach.rs:170-181`) then makes it green honestly when the remote
   answers. This changes a documented decision of `#target-reconnect` (D4/D5: "holding it live in
   the watcher's unreachable state"), so it needs the operator's call. The alternative is to keep
   the hold but report `is_active` only for `Ok(true)`-confirmed holds.
4. **A close must not resurrect.** On the close path, the client cancelled by
   `stop_what_holds_the_worktree` should not be passed to `hold_detached_agent`. The close already
   owns the session's fate. It should report the target unreachable and leave the session
   not-live with the close pending, rather than green.

Regression tests for each:

- an ended-then-restarted Coder session with an unreachable target lists `is_active = false`;
- a closed (marker) session is never re-attached;
- a close against an unreachable target leaves no detach hold.

Use the in-memory `TmuxLocation` fakes, not a real Coder host.
