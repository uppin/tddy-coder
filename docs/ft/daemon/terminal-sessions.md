# Multiple Tools per Session (Bash tool)

> **Updated: 2026-07-28** — Lazy replay & scroll-up history. `StreamTerminalOutput` now sends the
> **current last frame first**, tagged with absolute byte offsets (`start_offset`/`end_offset`/
> `at_oldest`); older history is fetched on demand via the new `GetTerminalHistory` RPC as the user
> scrolls up, fetched **forward** from offset `0` toward the anchor, one chunk at a time, until
> `at_end` terminates the fill. `SessionTerminalOutput` gains `start_offset`/`end_offset`/`at_oldest`
> fields; `GetTerminalHistory` uses `from_offset`/`until_offset` + `at_end`. The duplicated PTY-
> over-RPC bridge logic is unified into the shared `tddy-terminal-rpc` crate; the daemon and coder
> terminal handlers now delegate to it. See § Lazy replay & scroll-up history below.
>
> **Updated: 2026-06-29** — PTY tools (claude-cli, bash) are spawned via `PtyRuntime` into the shared
> `TaskRegistry` and appear in `tasks.TaskService.ListTasks`. `PtyRegistry` holds resize/control
> handles keyed by `task_id`. Terminal RPCs remain the external contract (compat layer).
>
> **Updated: 2026-06-26** — `StreamTerminalOutputRequest` gains `initial_cols`/`initial_rows`: daemon resizes PTY before replay, drains stale broadcast, triggers SIGWINCH — eliminates 220-col garbling on browser reconnect. `PtyHandle::send_input` strips OSC resize escapes. `kill_all()` added for clean daemon shutdown. Capture limit raised 64 KB → 512 KB.
>
> **Updated: 2026-06-25** — Reframed from "attachable terminal sessions" to **running multiple
> tools per session**. A session hosts identified tool instances; this release defines the **Bash**
> tool (a shell that takes no inputs and opens on the worktree). The RPC surface keeps its
> terminal-oriented names; each started terminal is a Bash tool instance.

## Summary

A tddy session can run **multiple tools**, not just the single `claude` CLI process it spawns
today. Each tool is a `portable-pty` process managed by `tddy-daemon`'s `ClaudeCliSessionManager`,
reusing the existing `PtyHandle` mechanic (PTY master + broadcast output + rolling capture-replay +
stdin channel + exit-monitor cleanup).

The first additional tool is **Bash** — a shell tool defined the same way the Claude CLI tool is,
but it takes **no inputs** and simply opens on the session's worktree directory.

A started terminal can instead run any registered CLI harness — an **agent terminal**: Warp, Claude
Code, Cursor Agent, OpenCode or Muse Code beside the session's main agent, in the same worktree. See
[Agent terminals](#agent-terminals).

Every tool carries a stable **terminal id**: the original `claude` tool is identified by the
reserved id `"main"` (kind `"claude-cli"`), and each started Bash tool gets a fresh id (kind
`"bash"`). Clients manage tools over RPC — start, stop, list — and address a specific tool's I/O by
id. This release is **RPC-only** (no web UI integration).

## User Story

As a client of `tddy-daemon`, I want to run extra tools (starting with Bash) inside a running
session and manage them over RPC, so I can run a shell in the session's worktree alongside the main
`claude` tool — with each tool individually identified and addressable.

## Acceptance Criteria

### Identification
1. Every tool is identified. The main `claude` tool is listed under the reserved id `"main"`;
   started Bash tools receive fresh, unique ids distinct from `"main"`.
2. `ListTerminalSessions(session_id)` returns one `TerminalSessionInfo{terminal_id, kind, pid}`
   per running tool of that session — `kind` is the main tool's session type (`"claude-cli"`, …) for
   `"main"`, **`"bash"`** for started Bash tools, and the harness's session type (`"warp-cli"`,
   `"muse-cli"`, …) for a started agent terminal. A session is **active** while it has a running
   terminal of an agent's kind (the main or an agent terminal); `"bash"` and `"tmux"` terminals never
   make a session active — see [Session liveness](session-liveness.md).

### Start / Stop
3. `StartTerminalSession(session_id, kind)` starts the tool `kind` names, in the session's worktree,
   and returns the new `terminal_id`. An empty `kind` (or `"bash"`) is the **Bash tool**: the OS
   user's login shell, with no inputs; any other `kind` is a registered CLI harness, started as an
   [agent terminal](#agent-terminals). The shell is the
   user's passwd `pw_shell`, else the serving process's `$SHELL`, else `/bin/bash` — the passwd entry
   first because a daemon started by systemd or nix has a `$SHELL` of its own that is not the target
   user's interactive shell, and a terminal opened with it comes up in the wrong shell with none of
   the user's rc files. A `pw_shell` that refuses logins (`/usr/sbin/nologin`, `/bin/false`) is
   skipped.
   - **The session's worktree** is the live main terminal's while the session's agent runs. A
     **stopped** session has no main terminal, so the worktree is the one its session directory
     records (`<data dir>/sessions/<id>`: the changeset's worktree, else `.session.yaml`
     `repo_path`) — the same record a resume reads. Tabs started there run as any tab does: on the
     host, as the daemon user, never inside the session's jail.
   - A stopped session whose directory records **no worktree on this host** — an unknown id, or a
     split session's agent half, whose checkout lives on another daemon — is refused with
     `FAILED_PRECONDITION` naming the session. There is no substitute directory: a shell opened
     anywhere else would look like the session and act on something else. A `session_id` that is
     not one path segment is `INVALID_ARGUMENT`.
4. The Bash tool uses the same PTY mechanic as the main tool: stdin is writable, output is
   broadcast and captured for replay.
5. `StopTerminalSession(session_id, terminal_id)` terminates the tool's process and removes it from
   the registry; it no longer appears in `ListTerminalSessions`.
6. `StopTerminalSession` with `terminal_id = "main"` is rejected with `INVALID_ARGUMENT` — the main
   `claude` tool is managed through session lifecycle (`SignalSession` / `DeleteSession`), not this
   API.
7. A session whose agent runs on a target (`StartSessionRequest.target`) serves its main terminal
   the same way: the terminal's local process is the remote-shell transport's client and the
   agent runs on the target, so streaming, input, resize and capture are unchanged; stopping the
   session ends the remote agent. A Coder workspace is such a target: the agent runs in the
   workspace through the `coder` CLI, with hooks delivered as on an SSH target.
   The agent on a target is the **target's own**: its bare command (`claude`, `agent`) is found on
   the target's login `PATH`, and its `HOME`, `PATH` and `TMPDIR` are the target's; only the
   spec's explicit environment travels from the daemon. A Cursor chat is minted on the target, in
   its worktree. Neither agent stops at a first-run dialog nobody on that pty would answer: a
   Claude start records the clone root (`~/.tddy/repos/<repo>`) as trusted in the target's
   `~/.claude.json`, with every project MCP server of its `.mcp.json` rejected, and a Cursor start
   on a target passes `--trust`. A local start still leaves both dialogs to the operator.

### I/O addressed by terminal id
7. The terminal I/O RPCs (`StreamSessionTerminalIO`, `StreamTerminalOutput`, `SendTerminalInput`)
   accept an optional `terminal_id`. Empty `terminal_id` resolves to `"main"` (backward compatible
   with existing clients).
8. Output streaming and input delivery target the addressed tool; an unknown `terminal_id` yields
   `NOT_FOUND`.

### Auth
9. Every RPC validates `session_token` (→ GitHub user → OS user) exactly like the existing session
   RPCs; an invalid token yields `UNAUTHENTICATED`.

## Agent terminals

`StartTerminalSessionRequest.kind` (field 4) chooses what a started terminal runs. Empty or `"bash"`
is the login shell; otherwise it is the session type of a registered CLI harness — `claude-cli`,
`cursor-cli`, `opencode-cli`, `muse-cli`, `warp-cli`. A kind names a registered harness, never a
command line, so a client cannot make the daemon run an arbitrary binary through a terminal.

An agent kind spawns that harness's **fresh interactive start**, as its CLI harness descriptor builds
it for a default launch, in the session's worktree under a fresh UUIDv7 `terminal_id`:

- no model, no first prompt, no resume, no provider route;
- a fresh conversation id for a harness that takes one (Claude Code's `--session-id`), never the
  session's own;
- no chat id for Cursor, which starts a new chat.

The binary is resolved exactly as for that harness's own sessions: its env var
(the spec's `binary.env`), then the spec's `binary.command` (a `<tddyhome>/tools/<id>.yaml`
override sets it), then the default name on `PATH`.
`ListTerminalSessions` lists the tab with the harness's session type as its `kind`, and
`StopTerminalSession` kills it and removes it from the list.

Refusals:

| Request | Status |
|---|---|
| `kind` is neither empty, `bash`, nor a registered harness | `INVALID_ARGUMENT` "unknown terminal kind …"; nothing is spawned |
| an agent kind on a **room-backed** (tddy-coder) session | `INVALID_ARGUMENT` "this session's terminals run bash only" |
| any started terminal on a **sandboxed** session | `FAILED_PRECONDITION` |
| the harness binary cannot be spawned | the spawn error, as for a Bash tool |

Like Bash tools, agent terminals get **no session environment** — no git identity, no `TDDY_SOCKET`,
no provider route, no `os_user` — are not stopped by `DeleteSession` or the main tool's exit, and are
**not persisted**: they do not resume after a daemon restart or a session resume. The web surface is
the `+` menu of [Session Terminal Tabs](../web/session-terminal-tabs.md).

Known limitation: an agent terminal gets no hooks or activity status of its own. A claude-cli
session's hooks are its own `--settings` file (`.tddy/hooks/<session_id>/claude-settings.json`),
which a `claude` started in a tab does not load, so a tab's activity is reported nowhere.

## Wrapped terminals

`StartTerminalSessionRequest.wrappers` (field 6, `repeated LaunchNode{kind, map<string,string>
properties}`, outermost first) says what a terminal runs wrapped in; empty runs `kind` directly. The
one wrapper accepted is `"tmux"` around an agent kind: the agent runs in a tmux session of its own as
the session's OS user and the tab is a client of it, so it survives its client and its daemon. Every
other wrapper is `INVALID_ARGUMENT`, naming it. Each started terminal is recorded in the session's tab
roster and closing it removes it — see [Session liveness](session-liveness.md#the-tab-roster).

## tmux terminals

A started terminal can attach to a **tmux session already running on the session's host**, on the
tmux server of the **session's OS user** — the sessions that user started in their own terminals.

- **`ListTmuxSessions(session_token, session_id)`** lists them: name, window count, attached-client
  count. The daemon runs `tmux -u list-sessions -F '#{session_name}\t#{session_windows}\t#{session_attached}'`
  as the OS user the token maps to (`-u`: without a UTF-8 locale — a daemon under systemd — the tmux client
  prints each tab as `_`, and no session would be listed). No tmux server running answers an **empty list**; a tmux that
  cannot be found or run answers `FAILED_PRECONDITION` naming tmux.
- **`StartTerminalSession`** with `kind = "tmux"` and `tmux_session = <name>` (field 5) starts
  `tmux -T clipboard attach-session -t =<name>` in the session's worktree, **as the session's OS
  user** — the same spawn path, and the same privilege drop, the main agent PTY uses. `=` makes tmux
  match the name exactly; `-T clipboard` is a per-client feature telling tmux this client accepts
  OSC 52, so tmux copy-mode copies are forwarded to the browser. **No option of a tmux session
  tddy did not create is changed.**
- **`StartTerminalSession`** with `kind = "tmux-new"` and `tmux_session = <name>` starts a tmux
  client on a **new** session: when tmux holds no session by that name, the daemon creates it in the
  worktree running the user's shell, with tddy's options (below); when a session of that name exists
  — the user's own, or an earlier tab's — it is left exactly as it is. The tab's client then runs
  `tmux -T clipboard attach-session -t =<name>`, spawned exactly as the attach tab is. The name is
  trimmed first. The worktree is resolved as for any started tab. The tab is then a tmux tab like an
  attached one — listed with kind `"tmux-new"` and its `tmux_session`, and stopping it detaches, so
  the session outlives the tab.
- **`ListTerminalSessions`** lists the tab with kind `"tmux"` and `TerminalSessionInfo.tmux_session`
  (field 4) naming the tmux session, so every viewer labels it the same. Every listed tab also carries
  its recorded launch chain in `TerminalSessionInfo.launch` (field 5).
- **`StopTerminalSession`** ends the tab's tmux client only, which **detaches** it: the tmux session
  keeps running, with one attached client fewer, and can be attached again from tddy or any terminal.

The tmux binary is `TDDY_TMUX_BINARY` when set and non-empty, else `tmux` on the daemon's `PATH`. The
listing inherits the daemon's environment, so the daemon's own `TMUX_TMPDIR` decides which socket
directory tmux reads.

Every tmux session **tddy creates** — the main agent's `tddy-<session id>`, an agent tab's
`tddy-<session id>-<terminal id>`, a tmux-new tab's session, and the tmux sessions the target tabs
make on a Coder/SSH target — is created with the session option `mouse on` and a `history-limit` of
10,000 lines, so the wheel behaves inside tmux as it does without it: tmux turns SGR mouse reporting
on at its client (the browser's terminal), then hands a wheel report to a pane program that tracks
the mouse, and scrolls its own history in copy-mode over one that does not. tmux applies
`history-limit` only to panes created after it is set, so a session is born on a placeholder window
(`tddy-boot`), given the two options, and only then given the window that runs the agent — the
placeholder is killed. The user's `~/.tmux.conf` is never touched, and no server-global option
beyond the existing `set-clipboard` rule is set.

Refusals, all before anything spawns:

| Request | Status |
|---|---|
| `kind = "tmux"` with an empty `tmux_session` | `INVALID_ARGUMENT` |
| a daemon that cannot become the session's OS user (not root, another user) | `FAILED_PRECONDITION` with the kernel's `CannotBecomeUser` message naming both accounts — the tab is **never** started as the daemon user |
| `kind = "tmux-new"` with an empty `tmux_session`, a whitespace-only one, or one containing `:` or `.` (tmux's target separators) | `INVALID_ARGUMENT` |
| a name tmux does not list for that user (`kind = "tmux"`) | `NOT_FOUND` |
| tmux not installed | `FAILED_PRECONDITION` naming tmux |
| a **room-backed** (tddy-coder) session — `ListTmuxSessions`, a `tmux` or a `tmux-new` kind | `FAILED_PRECONDITION` "this session's terminals run bash only; tmux is not offered here" |

A tmux tab on a stopped session starts in the worktree the session's record names, as every other
tab does. Like the other tabs it is not persisted across a daemon restart — but the tmux session it
attached to is the user's and survives, so it can simply be attached again. Daemon shutdown stops a
tab's client (detaching it) and never kills the tab's tmux session.

A **tmux-run agent** is the other tmux terminal: a CLI-agent session whose effective `run_in_tmux`
choice is to run in tmux — an explicit `true`, or an unset choice on a start naming a target — runs
its agent in a tmux session named `tddy-<session id>`, and its **main** terminal (`MAIN_TERMINAL_ID`,
kind `claude-cli`) is a client attached to it, recorded with that `tmux_session` — see
[Claude CLI session § tmux mode](claude-cli-session.md#tmux-mode-startsessionrequestrun_in_tmux--true).
`StartSessionRequest.run_in_tmux` is a tri-state (`google.protobuf.BoolValue`): `true` runs the agent
in tmux, `false` never does, and an unset choice is the daemon's default — a start naming a target
(Coder or SSH) runs in tmux, a start on this host does not (`#target-tmux-default` 1/2).
That session is an ordinary tmux session of the user, so `ListTmuxSessions` lists it and a tab can
attach to it. Unlike a tab's, it belongs to the agent: Delete kills it. Daemon shutdown only detaches
the main terminal's client, so the agent outlives the daemon. Its start enables clipboard forwarding
on it (window `allow-passthrough`, server `set-clipboard` from `external` to `on`), so a program's
OSC 52 copy reaches the viewer; `~/.tmux.conf` is untouched.

A **target session** (`StartSessionRequest.target`, a Coder workspace or ssh host) runs its agent in
tmux **on the target** unless the caller opted out — the unset choice is the target default
(`#target-tmux` 1/2, `#target-tmux-default` 1/2):

- **Preflight.** Before any worktree is cut, every effectively-tmux start and resume asks the
  target's login shell for `tmux` (`command -v tmux`, as the agent probe does). A target without it
  refuses `FAILED_PRECONDITION` naming tmux and the explicit opt-out (`run_in_tmux = false`); there
  is no fallback to a non-tmux run. A target the transport cannot reach refuses `UNAVAILABLE`, never
  reported as missing tmux.
- **Run.** The remote command is `cd <worktree> && $SHELL -lc '<the dropped client waited out>;
  <the session made with tddy's options when none lives>; exec tmux -T clipboard attach-session -t
  =tddy-<session>'`: the session is created on a placeholder window, given `history-limit 10000`
  and `mouse on`, then given the window that runs the agent's env -i login `exec`, and the
  placeholder is killed — a session already living under that name is left exactly as it is. The
  main terminal is the local transport
  client attached to it, and the session records `tmux_session: tddy-<session>`. Before making or
  attaching, the command first waits out a dropped client (`#term-buffer` 5/5): it polls
  `tmux list-clients -t =tddy-<session>` every 0.1 s for at most 100 polls (10 s) while it lists
  one — on tmux 3.6a a client killed while another connects can end the tmux server, and every
  agent in it with it. A client still listed at the bound is attached to anyway, and the command
  warns on stderr (`tddy: a client is still attached to tmux session …; attaching anyway`), which
  the terminal shows; a session that does not live, or a target with no tmux server, lists nothing
  and the wait ends at once. Once the agent is
  known to have started, the launch enables clipboard forwarding on the session (window
  `allow-passthrough`, server `set-clipboard` from `external` to `on`), so a program's OSC 52 copy
  reaches the viewer.
- **Identity is the tmux session name.** No pid file is written (the agent is the tmux server's child,
  not tddy's): the start waits for the pid of a pane the session's creation started with a command
  (`list-panes -s -t '=tddy-<session>:' -F '#{?pane_start_command,#{pane_pid},}' | grep -v '^$'`),
  so a probe landing while the session is still being made reads nothing instead of the placeholder's
  pid — the pane whose window the creation's `kill-window` would kill — and the session pointer's
  owner records that pid.
- **Dropped connection.** The local client exits and the session stays live while the agent keeps
  running (`#target-reconnect` 2/3): the exit is classified by probing `tddy-<session>` on the
  target (exit 255 or a missing tmux is *unreachable*, never *gone*), a detach watcher holds the
  session and polls the target, and the first stream of `main` attaches a new transport client
  with `tmux attach-session` — never `new-session -A`, so a re-attach never relaunches the agent —
  and every such re-attach (first stream and daemon start alike) first waits out a dropped client
  the way **Run** describes.
  A target that stays unreachable past the watcher's grace lists the session inactive without
  ending its agent. The start records `owner_subject` — who reached the target — so the watcher
  and the lazy re-attach, which have no caller, can resolve the target again; a record without
  one is left for Resume.
- **Resume** runs the same command: it re-attaches to a live agent, and makes the session again with
  tddy's options and starts the agent with its resume arguments when the tmux session is gone.
- **Stop** (`SignalSession`) signals the local client, so it detaches, as Stop of a host tmux run does.
  **Delete** kills `tddy-<session>` on the target (a session already gone is not an error; an
  unreachable target refuses the delete `UNAVAILABLE` and leaves the session intact) and never touches
  the daemon host's tmux. Resume's exit settle never looks for a target session's tmux on the
  daemon host; the daemon-start re-attach (next bullet) looks only on the target.
- **Daemon start** (`#target-reconnect` 3/3). The startup re-attach resolves every `[target, tmux]`
  main (from its `.session.yaml` `target` + `tmux_session`, since a target main records no roster
  entry) and every `[target, tmux, agent]` tab from the tab roster as the session's recorded
  `owner_subject`, through the target's tmux location, and restarts the session's hook-log
  follower. A target that cannot be reached, or whose owner's vault is locked, is left with that
  reason and handed to a detach watcher in its unreachable state; startup never blocks on a target
  beyond one exec deadline. A session without `owner_subject` is left ("records no owner subject")
  for Resume. `[target, tmux-attach]` tabs — a person's own tmux — are never re-attached.

A target session's **tmux tabs run on the target** too (`#target-tmux` 2/2):

- **`ListTmuxSessions`** for a session whose record names a target lists the target login's tmux
  sessions (its login shell is asked for `tmux`, then `tmux -u list-sessions`), resolving the target as
  the caller's subject. No tmux server is an empty list; no `tmux` on the target's login `PATH` is
  `FAILED_PRECONDITION` naming tmux; an unreachable target `UNAVAILABLE`. The daemon host's tmux is
  never listed for a target session.
- **`StartTerminalSession`** with `kind = "tmux"` or `"tmux-new"` and `wrappers: [target]` runs the
  tab command in the session's worktree on the target, as a local tab terminal (the transport's
  client): the session `<name>` made with tddy's options only when none lives — a person's own
  session is left exactly as it is, and is never waited on: the dropped-client wait is only for
  tddy's own sessions — then the tab attached to it. Attach first checks the target
  lists `<name>` (`NOT_FOUND` otherwise). Recorded `[target, tmux-attach]`.
- An agent kind with `wrappers: [target, tmux]` runs the tab command for the agent's session name
  on the target (the dropped client waited out first, then the session made with tddy's options
  only when none lives, running the agent's
  bare command — found on the target — in its window, then the tab attached), enables clipboard
  forwarding on the session (window `allow-passthrough`, server `set-clipboard` from `external` to
  `on`), all through the target's login shell — a session already living is attached to with
  forwarding enabled on it all the same. Recorded `[target, tmux, agent]`. **`StopTerminalSession`** of that
  tab kills its tmux session on the target (the roster's `stop_as` carries the caller, whose
  credentials reach the target); a tab attached to a person's tmux session only detaches.
- **`ResumeSession`** restores both chains the same way their start runs them: a person's tab with
  the guarded make-or-leave and attach, an agent tab the same with enablement — re-attached with
  forwarding enabled when the tmux session lives (`RESTORED`), made again in the worktree — the
  agent resuming its conversation when its harness can — when it is gone (`FRESH`, naming it). The
  daemon-start re-attach leaves target tabs for Resume: it runs with no caller, and a target's
  credentials resolve only for one. Neither ever consults the daemon host's tmux for a `target`
  chain.

When a tmux-run session has **no main terminal registered** but its tmux session is alive (its client
exited, or the daemon restarted), the first `StreamSessionTerminalIo`, `StreamTerminalOutput`,
`SendTerminalInput` or `GetTerminalHistory` addressing `main` **re-attaches** one before it is
answered. The service consults its host's `MainReattach` port only then — for terminal `main`, when the
store has no running one — passing the requester's OS user as it resolved it from the token, and asks
the store again. The daemon's port reads the session's record, checks the tmux session, and attaches a
client single-flight per session, without relaunching the agent; the coder participant's port
(`NoMainReattach`) never attaches anything. A session whose agent is gone is answered as before (its
recorded history).

The listing and every PTY spawn as the session's user (the main agent terminal and every tab) take
the **same decision** from the kernel's privilege plan: a daemon that cannot become that user refuses
with the same `CannotBecomeUser` message before any process or PTY opens, so the menu never lists
sessions on a host the tab would refuse.

Known limitation: the **mechanism** still differs — the listing drops privilege through the kernel's
`run_output_as_user` (`pre_exec`), a root daemon's tab through the PTY runtime's `setpriv` wrapper — see
[`docs/dev/todo/2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md`](../../dev/todo/2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md).

## Terminal Control Ownership (Single-Screen Mutex)

> **Updated: 2026-06-26** — Extends the multi-tool RPC surface with a per-session control mutex
> so that exactly one screen can send input at a time.

### Summary

A tddy session's terminals — the main `claude` terminal plus any Bash tools — may be connected
from multiple browser tabs or clients simultaneously. Today each client can send input, causing
conflicting keystrokes. The control mutex ensures exactly **one screen is the controller** at any
given moment; all other connected screens are **observers** (they still receive output).

### Acceptance Criteria

#### Control Lease

10. `ClaimTerminalControl(session_id, screen_id, steal=false)` grants a `control_token` when the
    session is uncontrolled or already controlled by the same `screen_id`.
11. `ClaimTerminalControl(session_id, screen_id, steal=false)` is **denied** (returns
    `granted=false`, `current_holder_screen_id` set) when another `screen_id` holds the lease.
12. `ClaimTerminalControl(session_id, screen_id, steal=true)` always grants a new `control_token`,
    evicting the previous holder and emitting a `ControlChangeEvent` to all
    `WatchTerminalControl` subscribers for that session.
13. A session with no active lease is "uncontrolled": all input RPCs are accepted regardless of
    `control_token` (backwards-compatible with clients that do not yet send the field).

#### Input Enforcement

14. `SendTerminalInput` with a `control_token` that does not match the current lease returns
    `FAILED_PRECONDITION` ("terminal controlled by another screen"). `StreamSessionTerminalIO` opens
    without the lease (watching is free) and answers each such input chunk with a refusal frame
    instead, keeping the stream open.
15. The enforcement is transport-agnostic: the token is validated at the `ClaudeCliSessionManager`
    level, independent of whether the RPC arrived over HTTP Connect or LiveKit.

#### Watch / Notification

16. `WatchTerminalControl(session_id, control_token)` emits an immediate snapshot event
    (`TerminalControlEvent`) containing `holder_screen_id` and `you_are_controller` (true iff
    the subscriber's token matches the current lease).
17. When the lease changes (steal), all active `WatchTerminalControl` subscribers receive a new
    `TerminalControlEvent` reflecting the new holder.

#### Auth

18. `ClaimTerminalControl` and `WatchTerminalControl` require a valid `session_token`
    (→ GitHub user → OS user); an invalid token yields `UNAUTHENTICATED`.

### Non-goals (this iteration)

- No heartbeat-based auto-release when the controlling browser tab closes. A disconnected
  controller retains the lease; the next screen reclaims via `ClaimTerminalControl(steal=true)`.
- No persistence across daemon restart (the control registry is in-memory).
- The lease granularity is **per-session**, not per-terminal-id within a session.

#### Daemon-side holders

A screen need not be a browser. The project-home agent's `ClaimSessionTerminal` claims the lease
with `steal=true` as `project-home:<home session id>`, and the daemon keeps the token on its behalf;
`SendSessionKeys` verifies it before every write, also for a jailed terminal, which does not check the
lease on its own input path. A browser takes control back by its own steal. See
[Project concept § Typing into a terminal](project-concept.md#typing-into-a-terminal).

---

## Session-scoped RPC routing & daemon-direct lifecycle

> The daemon is the **bootstrap/directory authority** and the **direct target for lifecycle
> control**; session-scoped `ConnectionService` methods for a LiveKit-backed (tddy-coder)
> session are served by the coder's own LiveKit participant. See
> [Session Participant RPC & Metadata](../coder/session-participant-rpc.md) for the coder side.

### Bootstrap / directory boundary

The daemon participant (`daemon-{instanceId}`) serves the calls the web makes **before or
without** an attached session participant:

- `StartSession`, `ConnectSession`, `ResumeSession`
- `ListSessions`, `ListProjects`, `ListAgents`, `ListTools`, `ListEligibleDaemons`,
  `ListProjectBranches`

### Session-scoped surface delegated

For a LiveKit-backed session the coder's participant (`daemon-{instanceId}-{sessionId}`) serves
`ListExecTools`, `ListSessionToolCalls`, `ExecuteTool`, VNC and screen-sharing on
`connection.ConnectionService`, and the terminal family on
`terminal_session.TerminalSessionService`. The daemon serves all of it for **non-LiveKit**
(claude-cli / cursor-cli / opencode-cli / muse-cli / warp-cli / workspace) sessions, where no coder participant exists.

The coder answers **eight** of the nine terminal methods, `StreamSessionTerminalIO` among them, and
refuses only `WatchTerminalControl` with `Unimplemented` — its control lease is a permanent
self-grant, so a watch event from it would tell every screen it is the controller. Nothing in the web
reaches that method at this participant. For the eight both serve — including a bidi `SNAPSHOT` open,
which shows a coder-served terminal the same screen the daemon would — one session answers
identically whichever server a client reaches, asserted at the wire by
`packages/tddy-coder-cli/tests/two_server_parity_acceptance.rs`.

### `DeleteSession` / `SignalSession` — daemon-direct

The web calls `DeleteSession` / `SignalSession` **directly** on the daemon participant
(`daemon-{instanceId}`) with the caller's `session_token`; the coder is **not** on the path.
The daemon validates the token (GitHub user → OS user → session ownership) exactly as it does
for every other session RPC, performs process teardown / signalling, updates `.session.yaml`,
and returns the result. Daemon errors surface **verbatim** to the web caller. Serving these
daemon-direct keeps lifecycle control available even when the coder participant is
unresponsive, and lets the sessions list delete/signal an unattached row without a relay hop.

### Inspector data for sessions with no LiveKit participant

`SessionEntry` carries `bytes_in` / `bytes_out` / `last_data_received_at` fields. The daemon
populates these in `ListSessions` from the `GrpcSessionTerminal` traffic meter for
claude-cli / cursor-cli / opencode-cli / muse-cli / warp-cli / workspace sessions it owns (live counters), and reports zero / empty
for tddy-coder sessions that have no LiveKit participant (stopped). The web inspector renders
these when no per-session live runtime exists (see
[Session Drawer Screen § Inspector I/O bytes + last-data-received](../web/session-drawer.md#inspector-io-bytes--last-data-received)).

### What stays the same

- Process lifecycle ownership stays with the daemon: it spawns and tears down the coder
  process and owns the `.session.yaml` record.
- `session_list_enrichment.rs` (`SessionListStatusDisplay`) keeps enriching `SessionEntry`
  from disk for inactive and directory-listed sessions.
- Auth model is unchanged: `session_token` → GitHub user → OS user → session ownership,
  validated at the daemon for every `DeleteSession` / `SignalSession` (always daemon-direct).
- claude-cli / cursor-cli / opencode-cli / muse-cli / warp-cli / workspace sessions are served by the daemon on every coordinate.

---

## Lazy replay & scroll-up history

> **Added: 2026-07-28** — Replaces the eager full-capture replay with a last-frame-first model so a
> reconnecting/refreshing client sees content immediately, with older history loaded lazily as the
> user scrolls up. A reconnecting terminal resumes by offset instead of re-replaying the whole
> retained buffer, and a transient transport blip no longer evicts the runtime.

### Summary

Historically `StreamTerminalOutput` replayed the **entire** retained capture buffer on connect,
then tailed live output. For large scrollbacks this delayed the first paint and re-sent stale
pre-resize bytes. The replay model is now **lazy**: the server sends the **current last frame**
first (the bytes a full-screen client needs to render immediately), tagged with absolute byte
offsets, then tails live output. Older history is fetched on demand as the user scrolls up via
the new `GetTerminalHistory` RPC — fetched **forward** from offset `0` toward the anchor, one
chunk at a time, until the capture ring's anchor is reached.

### Wire contract

- `SessionTerminalOutput` carries three offset fields. In a `TAIL` / `FROM_OFFSET` stream they are
  populated **only on the initial replay frame** (live tail frames carry `0`); in a `SNAPSHOT` stream
  **every** data frame carries them (see [Snapshot on (re)connect](#snapshot-on-reconnect)):
  - `start_offset` — absolute offset of the first byte in `data`.
  - `end_offset` — absolute offset after the last byte in `data` (the **anchor** for older-history fetches).
  - `at_oldest` — `true` when the chunk reaches the capture ring's oldest retained byte (no older
    history exists to load by scrolling up).
- `GetTerminalHistory(session_token, session_id, terminal_id, from_offset, until_offset, max_bytes)` —
  server-streaming; yields **one** `TerminalHistoryChunk{data, start_offset, end_offset, at_oldest, at_end}`
  starting at `from_offset`, bounded by `until_offset` (the anchor), then closes. The client appends
  the chunk, advances `from_offset` to the chunk's `end_offset`, and calls again until `at_end = true`
  (reached `until_offset` / the capture tip).

### History of a stopped agent terminal

A session's agent terminal (`main`) keeps its history after its process exits, and after the daemon
restarts:

- The daemon **records** `main`'s retained capture — the same bounded window the live terminal keeps,
  with its absolute offsets — to `<data dir>/sessions/<id>/terminals/main.capture`. It is rewritten
  every 30 s while `main` runs, so a daemon crash loses at most that much, and once more when the
  process exits, **before** the terminal leaves the registry: whoever finds `main` gone finds the
  recording complete. A jailed `main` is recorded the same way; its final write happens when the
  session's sandbox state is removed (delete, or a resume replacing it).
- **Deleting** a session ends its recording before its directory is removed: nothing the agent's exit
  writes brings the directory of a deleted session back.
- `GetTerminalHistory` for `main` of a session with **no running `main`** answers from that file, with
  the same chunks, offsets and `at_oldest` / `at_end` flags the live terminal answered.
- A **running** `main` always answers from its live capture; its recording is never read.
- History is read-only: `StreamTerminalOutput`, `StreamTerminalIO`, `SendTerminalInput` and resize on
  a stopped `main` stay `NOT_FOUND`. A session with neither a running `main` nor a recording answers
  `NOT_FOUND`, as does any other stopped terminal id — started tabs (bash, harness tabs) are not
  recorded.
- Disk use is at most one capture window (64 KiB) per session.

### Snapshot on (re)connect

A terminal that connects or reconnects is shown **the current screen**, rendered correctly and at
once — never a stale or blank screen waiting for a resize. The host (daemon or coder) keeps a **screen
model** for every terminal, fed by its output at the PTY's size, and `StreamReplayMode::SNAPSHOT` on
the bidi `StreamSessionTerminalIO` open message (or on `StreamTerminalOutputRequest`) asks for it.

- **The snapshot frame** comes first: `snapshot = true`, one repaint that reproduces the visible
  screen and what is needed to render and drive it — both screen buffers with the alternate screen
  active or not, cursor position and visibility, colours and attributes, scroll region,
  origin/autowrap modes, saved cursor, charsets, tab stops, and the input modes (application
  cursor/keypad, bracketed paste, mouse tracking and encoding, focus reporting, cursor style). It
  begins with RIS, so a client writes it into its terminal as-is. `snapshot_rows` / `snapshot_cols`
  give the grid it was serialized at — the PTY's.
- **Ordering guarantee.** The snapshot reflects every output byte below its `end_offset` and none at
  or above it. Every later frame carries `start_offset` / `end_offset`; the first starts at the
  snapshot's `end_offset` and each starts where the previous ended — no gap, no duplicate. The
  snapshot's `end_offset` is the anchor for scroll-up history.
- **No nudging.** A snapshot open sends no SIGWINCH, no mode prologue and no raw replay. The PTY is
  resized to the client's grid first only when the open may drive the session and that grid differs.
- **Input on the same stream.** Stdin messages carry a cumulative `input_offset` and are acknowledged
  with ACK frames as on `SendTerminalInput`.
- **Watching needs no lease; typing does.** Any screen may open the stream and is shown the screen
  and its live output — including one without the lease, or one re-opening after another screen took
  control. Its grid is ignored (it cannot resize the PTY). A chunk presented without the control
  lease, the opening message's included, is dropped —
  it never reaches the PTY — and answered with a refusal frame (`refused_input_offset`,
  `input_refusal` "terminal controlled by another screen"); the stream stays open, so re-claiming
  control resumes typing.
- **Jailed terminals snapshot at the jail's size.** The daemon cannot see or resize a sandboxed PTY,
  so the runner inside the jail reports the size it applied — once when the PTY opens and again
  after every resize — in order with its output. The daemon's screen model follows each report at
  that point in the output stream, so the snapshot is serialized at the jail's current grid. A jailed
  terminal that has not reported a size yet refuses a `SNAPSHOT` open with `FAILED_PRECONDITION`; it
  is never serialized at a guessed size.
- A watcher whose grid differs from the PTY's sees the snapshot at the PTY's size.

The web terminal opens **every** stream this way (see [Web terminal](../web/web-terminal.md)).

### Resync at any point

> **Added: 2026-10-25** (`#term-snapshot` 2/4, [#761](https://github.com/uppin/tddy-coder/pull/761))

A long-lived stream can still diverge — a slow link, a subscriber that cannot keep up. On a stream
opened with `SNAPSHOT` the client can be shown the current screen again **at any time**, without
reconnecting:

- **On request.** `SessionTerminalInput.request_snapshot`, on **any** message of
  `StreamSessionTerminalIO` (not only the first). Input bytes on the same message are applied to the
  PTY first; then the host sends a snapshot frame at a new sequence point and continues live from its
  `end_offset`, with the same ordering guarantee as the opening snapshot. Asking is a read: a watcher
  without the control lease may ask, and the request is never refused.
- **On lag.** A subscriber the host's live output outran is sent a fresh snapshot instead of a gap.
- **In the web terminal.** The browser checks every frame's `start_offset` against the previous
  `end_offset`. A frame that does not continue the screen is not painted, and the terminal sends one
  `request_snapshot` on the same stream; it keeps the last consistent screen until the snapshot lands.

`TAIL` / `FROM_OFFSET` streams are unchanged: they carry no snapshot frames, ignore
`request_snapshot`, and a lagged subscriber still skips the dropped bytes. No resync is timed or
heuristic — only a request, a lag or a detected gap triggers one.

### Legacy replay modes (`TAIL` / `FROM_OFFSET`)

`StreamTerminalOutput`, `SendTerminalInput` and the `TAIL` / `FROM_OFFSET` modes remain for non-web
clients. `StreamTerminalOutputRequest` (and the bidi open message) carry a `mode` + `from_offset` so a
terminal that has already synced its state resumes by offset instead of re-replaying the whole
retained buffer.

- **`TAIL`** (default, first connect): the server sends the mode prologue + the current last-frame
  tail chunk (tagged with absolute offsets), resizes the PTY to the client's dimensions, drains the
  pre-resize broadcast, then bridges live output. The resize is **driving**, not watching: it is
  applied only when the open's `control_token` holds the session's control lease, or nobody holds
  it. A screen watching a session another screen drives opens at the driver's size, and resizes it
  only once its own claim lands (the client re-sends its grid each time it gains the lease).
- **`FROM_OFFSET`** (reconnect): the server sends the mode prologue + chunked catch-up via
  `replay_from(from_offset, tip, …)` until `at_end`, then live output. No tail chunk, no PTY
  resize/drain — a terminal that already holds state up to `from_offset` receives only the bytes it
  missed, with no duplicate content.

The replay params are read only from the first message of a bidi stream. The legacy prologue carries
the mouse modes only, so a `TAIL` / `FROM_OFFSET` attach is not told the program is on the alternate
screen; a snapshot is.

### Room-carried terminals (`terminal.TerminalService/StreamTerminalIO`)

> **Added: 2026-10-25** (`#term-snapshot` 4/4, [#763](https://github.com/uppin/tddy-coder/pull/763))

A session carried over its own LiveKit room serves its terminal on `terminal.TerminalService`
instead of `StreamSessionTerminalIO`, and it opens the same way: with the current screen, not a
replay of raw output and a forced redraw.

- **Snapshot on open.** The first frame of every `StreamTerminalIO` is a snapshot
  (`TerminalOutput.snapshot = true`): one repaint of the visible screen beginning with RIS, taken at
  a sequence point. Every frame carries `start_offset` / `end_offset` with the same ordering
  guarantee as the host's snapshot: the first delta starts at the snapshot's `end_offset`, each
  later one where the previous ended.
- **Resync at any point.** `TerminalInput.request_snapshot` on any message after the first (the
  opening snapshot already answers the first) is answered with a fresh snapshot at a new sequence
  point; bytes on the same message are applied first. A subscriber the PTY's output outran is sent
  one unasked.
- **No nudging.** No raw replay, no SIGWINCH. A PTY terminal whose size is not yet known refuses the
  open with `FAILED_PRECONDITION`, never serializing at a guessed grid.
- **The coder's own TUI answers it too.** `TerminalServiceVirtualTui` stamps each connection's
  output with offsets and sends its first frame, and every full repaint (a `request_snapshot`, a
  resize), led by RIS and flagged as a snapshot. Answering a request repaints at the current size —
  it never resizes — and mouse tracking is re-enabled after each repaint.
- **In the web terminal.** The room feed asks for a snapshot in the first message of every open, and
  checks every frame's offsets; a frame that does not continue the screen is dropped and one
  `request_snapshot` goes up the same stream.

A client that reads only `data` still renders a snapshot correctly, because it begins with a
terminal reset. Scrollback for room-carried sessions still comes from the host's
`GetTerminalHistory`; the room's offsets are the host capture's, so the fill is anchored.

### Client reconnect & null-client pause

The web client (`GrpcSessionTerminal`) opens with `SNAPSHOT` on every (re)connect. Its `client` is
`ConnectionClient | null`: a **null client** (a transient transport blip) **pauses** the terminal — it
stays mounted (its scrollback and the ghostty instance survive), input is queued — and re-opens with a snapshot when a
non-null client returns. Only a stream-end with a **valid** client (a real `pty_done`) evicts the
runtime.

### Client scroll-up protocol

1. On connect, the client receives the snapshot frame (or, on a legacy open, the initial replay
   frame) carrying `end_offset` (the anchor) and `at_oldest`.
2. When the user activates "Load earlier output" (or scrolls up on the live terminal) and `at_oldest`
   is false, the client shows a loading indicator, forward-fills a second, read-only older-history
   "page" terminal **in the background**, and calls
   `GetTerminalHistory(from_offset = 0, until_offset = end_offset)`, appending the returned chunk's
   bytes to the page terminal.
3. The next call uses `from_offset = <previous chunk's end_offset>`, advancing forward toward the
   anchor.
4. A chunk with `at_end = true` (or an empty/null chunk) terminates the forward fill — the client
   stops issuing further calls, the loading indicator disappears, and the page terminal **swaps to
   the foreground** (the live terminal stays mounted underneath and current). "Back to live" (or a
   scroll-down-at-bottom gesture on the page terminal) swaps back instantly.

The web client's forward-fill state machine lives in
`packages/tddy-web/src/lib/terminalHistoryLoader.ts` (`TerminalHistoryForwardLoader`);
`GhosttyTerminalSession` owns the overlay double-buffer paging end-to-end: it captures the anchor from
the initial frame, renders two interchangeable overlaid terminals (live `scrollback: 0` always
mounted & streaming; page `scrollback > 0`), shows a loading indicator while forward-filling the
page terminal in the background, swaps it to the foreground on `at_end`, and swaps back on
"Back to live" / scroll-down-at-bottom — all via the history fetcher its
`TerminalFeed` carries (`GrpcSessionTerminal` builds it for a host-served session). (The live terminal stays at `scrollback: 0` to preserve the
no-duplicate-pane fix; the page terminal carries `scrollback > 0`. The
`onRegisterLoadOlderHistory` indirection is removed.)

### One PTY-over-RPC surface

`terminal_session.TerminalSessionService` is the terminal surface, and `tddy-terminal-rpc` owns all
of it: the proto, the nine handlers, and the `bridge` module carrying the
streaming, snapshot, replay, ACK, refusal, resize and input-forwarding logic behind the `TerminalSession` /
`TerminalSessionStore` async traits. There is exactly one terminal message set and one implementation
of the offset contract.

Two processes serve the coordinate. `tddy-daemon`'s `DaemonTerminalSessionStore` resolves a
claude-cli `PtyHandle` or a jailed session's PTY — a composite, so a sandboxed terminal is an ordinary
terminal to the bridge rather than a branch inside it. `tddy-coder`'s `CoderTerminalSessionStore`
resolves its own bash tabs. Neither writes a handler. The screen model and snapshot live in
[`tddy-task`'s `TerminalCapture`](../../../packages/tddy-task/docs/terminal-capture.md).

Implementation reference:
[terminal-session-service.md](../../../packages/tddy-terminal-rpc/docs/terminal-session-service.md).

The **client** half is in the same crate: `pty_relay::{PtyRelayConfig, run_pty_relay}` is the relay
that attaches a local terminal to a session — spawning a command in a local PTY, or starting and
connecting to a daemon session (including a sandboxed one) over HTTP or LiveKit, four dispatch modes
selected by which fields are set. `tddy-tools pty-relay` keeps only the clap surface that builds the
config. Both relays share one termios guard and terminal-size probe (`local_terminal`) rather than
declaring one each.

Attaching to a daemon session over **HTTP** never touches LiveKit, so a LiveKit server that is down
or misconfigured does not affect it. Over **LiveKit** (`--livekit-url`) the relay first asks the
daemon to open the session's room with `OpenSessionRoom`, then joins it and waits for the daemon's
participant; a daemon whose LiveKit cannot be reached fails that call, naming the room, and the
relay exits with it rather than waiting for a participant nobody put there. See
[Session rooms](session-room.md#when-the-room-is-created).

---

## Non-goals (out of scope)

- Persisting tools across daemon restart (tools are in-memory, like the main terminal today).

> **Update (session-terminal-tabs):** two former non-goals are now delivered — **Web UI integration**
> (a terminal tab bar; see [Session Terminal Tabs](../web/session-terminal-tabs.md)) and **a LiveKit
> bridge for Bash tools** (coder/LiveKit sessions serve `terminal_id`-addressed terminal RPCs from
> their own participant; see [Session Participant RPC & Metadata](../coder/session-participant-rpc.md)).
> The PTY plumbing that both the daemon and the coder use now lives in the shared `tddy-pty` crate.
- Tools that take inputs. A `kind` is a tool choice, not tool inputs: Bash and agent terminals both
  start with no per-start inputs.
- Configurable Bash binary — the Bash tool is built-in (the OS user's login shell, falling back to
  `tddy_terminal_rpc::login_shell::DEFAULT_LOGIN_SHELL`); no config entry is required.
  *(Added: 2026-06-25.)*

## Architecture

### Registry & identity
`ClaudeCliSessionManager`'s registry becomes two-level: `session_id → (terminal_id → PtyHandle)`.
`PtyHandle` carries `terminal_id` and `kind` (the main tool's session type, `"bash"`, an agent
terminal's harness session type, or `"tmux"`), and `tmux_session` for a tmux terminal. The main `claude`
tool is inserted under the reserved id `MAIN_TERMINAL_ID = "main"`; `get(session_id)` remains a
convenience that returns the `"main"` tool so existing call sites are unchanged. The PTY
exit-monitor removes the tool by `(session_id, terminal_id)`.

### Tools & spawn
`spawn_in_pty` is generalized to accept a prebuilt `argv` plus `terminal_id`/`kind`, so both the
`claude` tool (`build_claude_argv`) and the Bash tool (`[shell_path]`) share the same I/O
threading, capture, and cleanup. The Bash tool's shell is resolved by
`tddy_terminal_rpc::login_shell::login_shell_for` at the RPC layer; the manager takes a resolved
`shell_path` argument (no test-only branches) and labels the instance kind `"bash"`. An agent
terminal's argv is built by the daemon's terminal roster from the harness descriptor and spawned by
`CliSessionManager::start_agent_terminal` under the harness's session type as its kind. Neither takes
per-start inputs. A tmux terminal's attach argv is built by the roster too (with `tddy_cli_sessions::tmux`) and spawned
by `CliSessionManager::start_tmux_terminal` with `os_user: Some(_)` — the only started tab that runs as
the session's OS user rather than the daemon user.

### Lifecycle
`StopTerminalSession` signals the tool's pid (reusing the SIGTERM/SIGKILL helper used by session
deletion) and removes the registry entry; this is idempotent with the exit-monitor's own removal.

### RPC surface (`terminal_session.TerminalSessionService`)
All ten terminal methods answer at this coordinate: the three lifecycle methods
`StartTerminalSession` / `StopTerminalSession` / `ListTerminalSessions` (terminal-named for
continuity; each operates on a tool instance), `ListTmuxSessions`, the four I/O methods, and the two
control methods.
Every I/O message carries an optional `terminal_id`, empty resolving to `"main"`.

A client reaches it at the same endpoints as every other service the daemon registers — `/rpc` over
Connect-HTTP, the LiveKit common room, and the local UDS socket — because it is a `ServiceEntry`
registered beside them rather than a second endpoint. The generated tonic adapter is what the socket
mounts, which is how `tddy-sandbox-app` inside a jail opens its bidirectional terminal stream.
