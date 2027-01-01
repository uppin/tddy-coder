# Warp CLI Session

> **Related:** [OpenCode CLI session](opencode-cli-session.md) and [Muse Code CLI session](muse-cli-session.md)
> — the sibling session types it shares one start and resume path with; [Claude Code CLI session](claude-cli-session.md)
> and [Cursor Agent CLI session](cursor-cli-session.md). All five are registered through one **CLI harness
> descriptor** and share `CliSessionManager`, `StreamSessionTerminalIO` and the web terminal mount.
>
> **Also runs as an agent tab:** the harness can be opened as an extra terminal inside another session, beside that session's main agent in its worktree — see [Session terminal tabs](../web/session-terminal-tabs.md).

## Summary

A session type, `warp-cli`, that runs Warp's interactive Agent CLI (the `warp` binary, separate from
Warp.app) in a PTY in a daemon-cut git worktree. The operator picks **Warp** as the session type in the
web **Create session** pane and gets direct terminal access to Warp's agent. There is no model to
choose: Warp has no model flag, and the model is picked inside Warp with `/model`. The session runs on
the person's own Warp sign-in; it takes no [provider account](provider-accounts.md).

The session is **resumable**. Warp prints `warp --resume <TOKEN>` as it exits; the daemon reads that
line from the terminal's output and records the token beside the session, and **Resume** relaunches
`warp --resume <TOKEN>`, so the conversation continues where it stopped.

Only the interactive TUI is integrated — argv, no stream parsing. Warp's headless runner
(`oz agent run`) is not used.

## Start session

1. The **Create session** pane's session-type toggle offers **Warp** (`create-session-type-warp-cli`)
   after **Muse Code**. When selected the pane shows the branch fields with the **Create remote branch**
   toggle. It shows no **Model**, **Provider**, first prompt, sandbox, managed codebase, specialized
   agents or semantic index, and the request sends none of them. **Start New Session** is enabled once
   a project is chosen — no model is needed.
2. **Start New Session** issues `StartSession` with `session_type = "warp-cli"` and an empty `model`.
3. The daemon cuts a worktree for the session on `warp-cli/<short id>` when `new_branch_name` is empty
   (`harness_from_spec::cli_branch_intent`: `BranchIntentPolicy::cli_agent("warp-cli", false)` — the spec declares no `branch_name_required`), pushing it when **Create remote branch** is set.
4. The daemon spawns `warp` in the worktree, with no arguments.
5. `StartSessionResponse` returns `session_id`; LiveKit fields are empty.

Refused starts, each before anything is cut or spawned:

| Request | Status |
|---|---|
| `sandbox = true` | `FAILED_PRECONDITION` "the sandbox runner does not host warp-cli: warp cannot run in the jail: its spec's placements are [host]" — `warp.yaml` declares `placements: [host]`, and the refusal comes before any provider route is resolved |
| `managed_codebase = true` | `INVALID_ARGUMENT` — Warp has no workflow of its own for a managed codebase to drive |
| a provider account chosen (`provider_account_id`) | `INVALID_ARGUMENT` "Warp cannot be pointed at another provider; it always runs on its own vendor" — the refusal Cursor gets, checked before the empty-model refusal so it names Warp |

A person's **Default for** a harness has no Warp row, so a start that names no account never picks
one up.

## The binary

`warp` is the standalone **Warp Agent CLI** — a separate product from Warp.app, which bundles only
its own GUI and the headless `oz` CLI, neither of which the session can use. Install it:

- `brew install --cask warp-agent-cli` — the Homebrew core cask (macOS 14+), links `warp` into
  `/opt/homebrew/bin`, which a daemon started from a normal shell finds on its `PATH`.
- Warp's own installer, `curl -fsSL https://app.warp.dev/download/agent-cli | bash` — self-updating;
  if it lands the binary outside the daemon's `PATH`, point the daemon at it explicitly below.

The CLI starts from an allow-listed environment and its spec passes no provider key through
([Harness profiles § The agent's environment](harness-profiles.md#the-agents-environment)).

The CLI carries its own sign-in — a browser/device-code login on first run, separate from the Warp
desktop app's — so a first session's terminal may open on the login flow before any conversation.

`TDDY_WARP_CLI` (the spec's `binary.env`) when set and non-blank, else the `binary.command` of the
`warp` spec, `warp` on `PATH`. A different binary is declared by overriding the spec
([Declared tools](../../../packages/tddy-actions/docs/declared-tools.md)):

```yaml
# <tddyhome>/tools/warp.yaml — replaces the built-in `warp` spec whole (same `id`)
id: warp
binary: { command: /opt/homebrew/bin/warp }
# …the rest of the built-in spec, unchanged
```

A `cli_harnesses:` section in `daemon.yaml` is refused at start-up
([Removed `daemon.yaml` sections](systemd-install.md#removed-daemonyaml-sections)).

## Models

`ListAgentModels("warp-cli")` answers an empty list with no default. The model is chosen inside Warp.

## The resume token

Warp prints its resume handle only as it exits, so the token is an output of the run. `warp.yaml`
names the reader as `resume: { adapter: warp-resume-token }`, and the host launch runs it as the
terminal's exit hook:

- Every time the session's `warp` process exits, the daemon reads the tail of that terminal's output
  (the last 64 KiB), strips terminal escape sequences (CSI, OSC, DCS and the other string sequences,
  single-character escapes) and normalises `\r`, then takes the token of the **last**
  `warp --resume <TOKEN>` line. It records it in `.session.yaml` as `harness_resume_token`.
- The read happens once the process has exited **and** its output is complete, before the terminal is
  deregistered. A resume issued right after an exit waits for that read to finish, so it continues the
  conversation the run just printed.
- It happens on **every** exit, so a resumed run that prints a new token replaces the old one.
- An exit that printed no token — `warp` killed by a signal, crashed, or the daemon stopped first —
  leaves the recorded token unchanged. A session that has never exited cleanly has none.
- Nothing but `harness_resume_token` is written, and only when a token was found.

Only a spec with a `resume` adapter gets the hook; OpenCode and Muse Code declare none, so they never
record a token. A session run in tmux reads the same line from its pane's final screen instead — see
[§ tmux mode](#tmux-mode).

## Resume

**Resume** relaunches `warp --resume <TOKEN>` in the session's worktree when a token is recorded. With
no recorded token it relaunches plain `warp` — a fresh conversation in the same worktree — and never
passes a bare `--resume`. Resume marks the session active again. A resume whose worktree is gone is
refused with `FAILED_PRECONDITION`.

The conversation continues only if Warp was let exit normally (`/exit`, or Ctrl+C twice) at least
once; a session whose `warp` was killed resumes into a fresh conversation in the same worktree.

## tmux mode

A Warp session started with **Run the agent in tmux** (`run_in_tmux = true`) runs `warp` in a detached
tmux session on the host, as the session's OS user, with everything
[Claude CLI § tmux mode](claude-cli-session.md#tmux-mode-startsessionrequestrun_in_tmux--true) describes and the same refusals.
What differs is where the resume token is read from:

- **The pane is kept.** The tmux session is created with `remain-on-exit` (`set-option -t =<name>:
  remain-on-exit on`), so when `warp` exits its pane stays, dead, with its final screen. The option is
  set in the same tmux invocation that makes the agent's window (`new-window … ; set-option …`), so a
  `warp` that exits within milliseconds of its start still leaves its pane.
- **The final screen is complete.** tmux closes a pane as soon as its process exits and drops what it
  has not read from the terminal yet, which can be the token `warp` prints right before it exits. The
  pane's process is therefore a shell that runs `warp` and, once `warp` has exited, asks the terminal
  for its cursor position and ends on the answer: tmux answers in order, so by then it has read
  everything `warp` printed. The session's `pid` is `warp`'s own, recorded on the pane as the tmux
  option `@tddy_agent_pid`, so stop, delete and liveness act on `warp` and not on the shell. A pane
  that ends without having run `warp` fails the start.
- **The agent's exit runs the reader, a client's never does.** A watcher polls the pane
  (`display-message -p '#{pane_dead}'`, once a second). Once the agent has exited, the reader runs on
  the pane's whole scrollback (`capture-pane -p -S -`) exactly as on a PTY run's output — the last
  `warp --resume <TOKEN>` line is recorded as `harness_resume_token` — and then the tmux session is
  killed, which ends the client. A client that exits (a detach) while `warp` runs reads nothing. A
  resume right after the exit waits for the reader, as for a PTY run.
- **After a daemon restart** the first stream of the session's `main` terminal re-attaches it (as a
  `warp-cli` main, same `pid`, `warp` not relaunched) and watches the agent again, so a `warp` that
  exits later — with no client attached — still records its token. A pane found already dead at that
  point runs the reader on its final screen and attaches nothing. Daemon shutdown stops the watchers
  still polling (never a reader already running); the next daemon's watcher runs it.
- **Resume** re-attaches while the tmux session is alive and its agent runs; otherwise it starts a
  fresh tmux session running `warp --resume <TOKEN>`. A Resume that finds the pane already dead —
  `warp` exited while no daemon watched it — first runs the reader on that final screen and ends the
  tmux session, so it continues the conversation that run printed.

## Terminal access, persistence and delete

As for [OpenCode](opencode-cli-session.md#terminal-access): the PTY is served over the daemon's own
connection and `ConnectSession` names no terminal room. `.session.yaml` holds `session_type: warp-cli`,
`repo_path` (the worktree), `pid`, `status` and, after the first exit that printed one,
`harness_resume_token`. It holds no `model`. `ListSessions` shows `agent` as `warp-cli`. There are no
activity-status hooks.

Context files served to the session's agent: `AGENTS.md`, `.agents/**` and `WARP.md`, on top of the
shared base.

**Delete** stops the process and removes the session directory and its daemon-managed worktree (a
client-supplied checkout is kept).

## Unconfirmed

The flags, the exit line and the context files come from Warp's published reference
(docs.warp.dev, 2026-10); no real `warp` binary was available to check them against (Warp.app bundles
only `oz`). Tests pin them as documented. The exit-line format is the riskiest fact, because the token
reader depends on it.

## Out of scope

- Sandboxed Warp (a jailed `warp`).
- A Warp provider account (a `warp` preset delivering `WARP_API_KEY`): connecting an account probes an
  HTTP model endpoint, and a Warp key has none.
- Model selection, a first prompt, and `--auto-approve`.
- A headless `oz agent run` tool-session backend.

## References

- Warp Agent CLI reference: https://docs.warp.dev/agents/cli/reference/
- Warp Agent CLI overview: https://docs.warp.dev/agents/cli/
