# udoo: sessions get `SSH_AUTH_SOCK=/ssh-agent.socket`, the daemon gets none (investigation, 2026-12-04)

Read-only inspection of `mantas-udoo-ros` (`ssh mantas@10.4.66.10`) plus a grep of this repo. Nothing on the
host was changed. Times are the host's (EET, UTC+2).

## Summary

| Question | Answer |
| --- | --- |
| What is the `…agent.socket` path the session got? | **`/ssh-agent.socket`** — `$XDG_RUNTIME_DIR/ssh-agent.socket` with `XDG_RUNTIME_DIR` empty. It does not exist (`ssh-add -l` → `No such file or directory`). |
| Who set it? | The **host's `~/.bashrc:126`**, unguarded, run inside a process whose environment has no `XDG_RUNTIME_DIR`. tddy only supplies the empty environment; **no tddy code writes this path**. |
| Does the daemon have an agent? | **No.** Its startup environment has no `SSH_AUTH_SOCK` and no `XDG_RUNTIME_DIR`. The agent that holds the key exists (`/run/user/1000/ssh-agent.socket`) but nothing points the daemon's `git fetch` at it. |
| Did #1068 / #1102 / #1104 cause it? | **No — that code is not on udoo.** The installed `/usr/local/bin/tddy-*` binaries are from **2026-11-25 07:34** (before #1068, merged 2026-11-28). No `~/.ssh/tddy-agent*` link exists. udoo is not acting as a target of another daemon. |
| Unresolved | Why the daemon's fetches **worked until 06:22 today** with the same environment (see *Open question*). |

## Current state on udoo (observed 2026-12-04 ≈ 06:35)

**tddy processes**

- `tddy-supervisor` pid 2019443 (root) and `tddy-daemon` pid 2019460 (user `mantas`), both started
  **2026-11-25 07:34:14** and never restarted. `/etc/tddy/daemon.yaml` (2026-11-10) has no `git:` section, so no
  `GIT_SSH_COMMAND` is configured.
- Daemon startup environment (`/proc/2019460/environ`) keys, in full: `HOME INVOCATION_ID JOURNAL_STREAM LANG
  LISTEN_FDNAMES LISTEN_FDS LISTEN_PID LOGNAME MEMORY_PRESSURE_WATCH MEMORY_PRESSURE_WRITE PATH SHELL
  SYSTEMD_EXEC_PID TDDY_SUPERVISOR_SOCKET USER`. **No `SSH_AUTH_SOCK`, no `XDG_RUNTIME_DIR`.** (The supervisor's
  environ is root-only; `HOME=/root`.) Caveat: `/proc/<pid>/environ` is the startup snapshot — a runtime
  `setenv` would not show; the repo has no production `set_var("SSH_AUTH_SOCK")` (grep below), so this is
  believed complete.
- tmux: no `tmux` on the non-login `PATH`; sockets under `/tmp/tmux-1000/` (`default` from Dec 3 14:51, plus the
  Nov 25 `tddy-*` ones). The global tmux environment could not be read (no binary reachable); see *Not checked*.

**Agents on the host**

| Socket | State |
| --- | --- |
| `/run/user/1000/ssh-agent.socket` | Listening. `ssh-agent.service` (user unit `~/.config/systemd/user/ssh-agent.service`, created 2026-10-07: `ssh-agent -D -a %t/ssh-agent.socket`), active since **2026-11-26 18:53:03** (host reboot), pid 3037743. Holds 2 keys: `~/.ssh/id_rsa` (RSA, `SHA256:xuEu/Y9t…`) and the ED25519 `SHA256:dXxE8rjX…` (= `~/.ssh/uppin_ed25519.pub`). `ssh -T git@github.com` through it authenticates. |
| `/run/user/1000/gnupg/S.gpg-agent.ssh` | Listening, **no identities**. This is what `systemctl --user show-environment` exports as `SSH_AUTH_SOCK` (set by Xsession `90gpg-agent`; GUI login `DISPLAY=:10.0`). |
| `/tmp/ssh-{hCeKfOEsbNFJ,3q2Ou8iKHs7w,4OsKLkpRIK1q}/agent.*` | Three leftover `ssh-agent -s` (pids 2839377/2839866/2845192) from **2026-11-25 09:24–09:25**, still listening, unused. Matches the earlier observation. |
| `/ssh-agent.socket` | Does not exist. |

`~/.ssh/id_rsa` is passphrase-protected (`Proc-Type: 4,ENCRYPTED`), so without an agent `ssh` cannot use it:
`env -i HOME=$HOME PATH=$PATH ssh -T git@github.com` → `Permission denied (publickey)`; the same with
`SSH_AUTH_SOCK=/run/user/1000/ssh-agent.socket` → `Hi mantasindrasius!`; with `SSH_AUTH_SOCK=/ssh-agent.socket` →
`Permission denied (publickey)`. `~/.ssh/uppin_ed25519` (unencrypted) is also rejected by GitHub when offered
directly. `~/.ssh/config` (2026-12-01 21:35) only sets `AddKeysToAgent yes` and `IdentityFile ~/.ssh/id_rsa`; no
`IdentityAgent`, no `ControlMaster`.

**`SSH_AUTH_SOCK` across the user's live processes** (counted by reading each `/proc/<pid>/environ`):

| Value | Processes |
| --- | --- |
| `/ssh-agent.socket` | **22** — every one with an *empty* `XDG_RUNTIME_DIR`. Includes the `#1099` Cursor session's shell chain (`timeout 5400 ./dev scripts/ci-status.sh --watch`, `gh pr checks 1099 --watch`, `sleep 540`; started today 06:16–06:28, parent = the agent's `bash -O extglob -c …`), and the `fake-tddy-coder.sh` test daemons from nix-shell test runs on Nov 28, 29, 30 and Dec 2. |
| `/run/user/1000/ssh-agent.socket` | 2 |
| `/run/user/1000/gnupg/S.gpg-agent.ssh` | 10 (GUI-login processes) |
| `/tmp/ssh-k2OBCs91TwTa/agent.241648` | 2 (GUI session from Nov 26 20:15; the dir no longer exists) |

The `#1116` session's own Cursor node process (pid 1776609, started 06:23:06) has an unreadable environ
(`Permission denied`); the conclusion for it rests on the sibling `#1099` session's identical chain and on the
`.bashrc` mechanism below.

## Cause 1 — sessions: `~/.bashrc:126` expands an empty `XDG_RUNTIME_DIR`

```
# /home/mantas/.bashrc  (mtime 2026-10-24 18:32)
125  # ssh-agent (systemd user unit) socket
126  export SSH_AUTH_SOCK="$XDG_RUNTIME_DIR/ssh-agent.socket"
```

Written for a login where `XDG_RUNTIME_DIR=/run/user/1000` is set (and pairs with the Oct 7 systemd unit). The
agents a session starts run `bash -O extglob -c …` commands that source `~/.bashrc`. A session's environment is
minimal and has no `XDG_RUNTIME_DIR` (the daemon has none to pass on; the supervisor documents it gives sessions
"a minimal environment", `/etc/tddy/supervisor.yaml`), so the line yields `/ssh-agent.socket`. That overrides
whatever `SSH_AUTH_SOCK` the session was started with and points at a path that never exists. `git push` then
fails with `Permission denied (publickey)`.

- **When:** every session since the `.bashrc` edit on 2026-10-24 whose shell sources it without
  `XDG_RUNTIME_DIR`. The oldest surviving process carrying the value is from 2026-11-28 19:39; nothing older
  survives to check. It is not a change made today — today a new session simply hit it.
- **Host or tddy?** The host's dotfile is the writer. tddy's contribution is the environment it launches with
  (no `XDG_RUNTIME_DIR`), which is by design (supervisor "minimal environment") and not new.
- **No tddy writer:** `grep -rn 'ssh-agent.socket\|SSH_AUTH_SOCK'` over `packages/**/*.rs` finds only readers or
  target-side shell snippets (map below). The literal `/ssh-agent.socket` appears nowhere.

## Cause 2 — the daemon: no agent in its environment, and its `git fetch` does not look for one

Today's failures, all in `/var/log/tddy-daemon/daemon`:

```
06:30:10  tddy_worktree_service::service_helpers  GetWorktreeSyncState failed: git ["fetch","--quiet","origin"] failed: git@github.com: Permission denied (publickey).
06:30:16  tddy_session_split::service_util        start_cli_harness_session: create worktree failed: worktree setup failed: git fetch origin failed: … Permission denied (publickey).
06:32:44  (GetWorktreeSyncState, again)   06:32:49  (again)
```

Those are the **only 4** `publickey` errors in the whole log (since 2026-11-25). `.git/FETCH_HEAD` is empty
(06:30:15). Mechanism in code:

- `packages/tddy-git/src/remote.rs:42-48` (`git_remote_command`) sets only `GIT_TERMINAL_PROMPT=0`
  (and `GIT_SSH_COMMAND` if configured) and **inherits the daemon's environment** — so no agent. Its doc comment
  says this is the intended fail-fast for "a missing key/passphrase".
- `packages/tddy-worktree-service/src/worktree_sync.rs:99-104,182` and `home_worktree.rs:183` run plain `git`
  too.
- Contrast: the **clone** path does locate the agent. `packages/tddy-host-service/src/ssh_agent.rs:421-487`
  (`WellKnownAgentSockets`) finds the daemon's own `SSH_AUTH_SOCK` or `/run/user/<uid>/{ssh-agent.socket,
  gnupg/S.gpg-agent.ssh, keyring/ssh}`, and `packages/tddy-spawn/src/clone_env.rs:116-118` exports it for the
  clone. Worktree setup/sync fetches do not use it.

So on udoo the daemon (started by the supervisor, not from a login) has nothing to hand `git fetch`.

## Open question — why it worked until 06:22

The reflog shows daemon-style fetches (`fetch --quiet origin`) succeeding at 05:35:57 and 05:37:44, and the log
shows `fetch_integration_base` completing at 06:22:59; the first failure is 06:30:10. The daemon's environment,
the `ssh-agent.service` (since Nov 26), `~/.ssh/config` (Dec 1), the installed binaries (Nov 25) and
`daemon.yaml` (Nov 10) are all older than that. **No change on the host inside 06:23–06:30 was found**, and I
could not catch a failing `git fetch` child's environ to see which `SSH_AUTH_SOCK` it carried (45 s poll missed
the short-lived process). Candidates, none proven:

1. The earlier fetches were authenticated by something not visible from outside (an agent socket that was
   reachable and has since gone, e.g. a leftover agent in the process tree's ancestry, or the `ssh-add`-ed key
   in a now-different agent).
2. Those earlier fetches did not come from the daemon's process (reflog format is shared with agents' own
   `git fetch --quiet origin`), and the daemon's fetches have been failing silently/unlogged until a path that
   logs was hit — but the `GetWorktreeSyncState` error is logged on every poll, and none appear before 06:30.

To settle it: on the next failure, read `/proc/<git pid>/environ` of the daemon's `git fetch` child (loop
`pgrep -x git` as above but wider/faster), or run the daemon at `RUST_LOG=debug` with a `GIT_TRACE`.

## Not tddy (#1068/#1102/#1104): evidence

- Installed binaries (`ls -l --time-style=full-iso /usr/local/bin/tddy-*`): all **2026-11-25 07:34:12–13**.
  #1068 (`d511eeb1b`, 2026-11-28), #1102 (`3932a5743`, 2026-12-03 17:54), #1104 (`0ef597a16`, 2026-12-04 00:30)
  postdate them; the daemon running since 07:34:14 predates all three.
- `~/.ssh/` has **no `tddy-agent*` link** (full listing: `authorized_keys config id_rsa id_rsa.pub known_hosts
  known_hosts.old uppin_ed25519 uppin_ed25519.pub`). `~/.ssh` mtime 2026-12-01 22:14 is not one of those.
- udoo is used as a Cursor session host, not as an SSH target of another daemon: the only `sshd` entries in the
  user journal for today are this investigation's own logins from 10.4.66.250.
- The target-side code that pins `SSH_AUTH_SOCK=$HOME/.ssh/tddy-agent.sock` runs *on the target over a remote
  shell* (see map); it never runs on a host's own sessions.

## Code map (this repo)

| What | Where |
| --- | --- |
| Daemon `git fetch` env (inherits, no agent) | `packages/tddy-git/src/remote.rs:42-48`; `packages/tddy-worktree-service/src/worktree_sync.rs:99-104,182`; `home_worktree.rs:183` |
| `GIT_SSH_COMMAND` setter, config-driven (`git.ssh_command`) | `packages/tddy-daemon/src/main.rs:78`, `tddy-git/src/remote.rs:25-35` |
| Agent socket locator (reads only) | `packages/tddy-host-service/src/ssh_agent.rs:421-487` (`WellKnownAgentSockets`, `/run/user/<uid>/ssh-agent.socket` at :482) |
| Clone env exports the located agent | `packages/tddy-spawn/src/clone_env.rs:116-118`; `packages/tddy-agent-launch/src/clone_planner.rs:14` |
| **Target** sessions: pin to `$HOME/.ssh/tddy-agent*.sock` | `packages/tddy-agent-launch/src/target_git_key.rs:354-366` (#1102: probes `$SSH_AUTH_SOCK`, `$XDG_RUNTIME_DIR/ssh-agent.socket`, … then `ln` to `~/.ssh/tddy-agent.sock`); `remote_agent_launch/target_tmux_tab.rs:122-147` (per-tmux-session `tddy-agent-<session>.sock` link); `opencode_cli_spawn/session_start.rs:122` |
| Agent forwarding into target sessions | `packages/tddy-agent-launch/src/remote_agent_launch.rs:75-77,529-561` (#1068: daemon's `SSH_AUTH_SOCK` is forwarded only when the shell forwards the agent); `tddy-changeset/src/session_target.rs:31` (`forward_agent`) |
| Passphrase load into a target agent | `packages/tddy-agent-launch/src/target_git_key.rs`, `target_key_passphrase.rs:72-92` (#1104) |
| Production `set_var("SSH_AUTH_SOCK")` | none (only `GITHUB_TOKEN` in tests) |

Note the target-side snippet in `target_git_key.rs:356` reads `$XDG_RUNTIME_DIR/ssh-agent.socket` with the same
unguarded expansion; it is inside a candidate loop that tests each socket with `ssh-add -l`, so an empty
`XDG_RUNTIME_DIR` just yields a candidate that fails the probe — it cannot reproduce this bug.

## Fix options (none applied)

**Sessions (Cause 1)** — host-side, any one:

1. Guard the dotfile: `[ -S /run/user/$(id -u)/ssh-agent.socket ] && export SSH_AUTH_SOCK=/run/user/$(id -u)/ssh-agent.socket`
   (or `: "${XDG_RUNTIME_DIR:=/run/user/$(id -u)}"` before the line). Smallest and sufficient for sessions.
2. Do not export in `.bashrc` at all: put `SSH_AUTH_SOCK` in `~/.config/environment.d/` (systemd user env) —
   but sessions are not children of the user manager, so this alone does not reach them.
3. tddy side (product fix): give sessions the host user's agent explicitly — the locator in
   `ssh_agent.rs:421` already knows `/run/user/<uid>/ssh-agent.socket`; the session spawn env could set
   `SSH_AUTH_SOCK` (and `XDG_RUNTIME_DIR`) from it, and `.bashrc` lines then stay consistent.

**Daemon (Cause 2)**:

1. Product fix: use the same `WellKnownAgentSockets` resolution for the daemon's worktree-setup/sync fetches
   (`git_remote_command` and the worktree-service `run_git`) that the clone path already uses. Removes the
   dependence on how the daemon was started.
2. Config-only on udoo: `git.ssh_command: "ssh -o IdentityAgent=/run/user/1000/ssh-agent.socket"` in
   `/etc/tddy/daemon.yaml` (read at `main.rs:78`) — needs a daemon restart.
3. Start-env: give the supervisor-managed daemon `SSH_AUTH_SOCK=/run/user/1000/ssh-agent.socket` (service
   `env:` per `supervisor.yaml:30-31`) — needs a restart; note the agent socket is `mantas`-only and the daemon
   runs as `mantas` here, so it is reachable.

Cleanup (host, optional): kill the three Nov-25 `ssh-agent -s` processes and clear the stale
`SSH_AUTH_SOCK` in GUI-session processes.

## Not checked

- tmux's global environment (`tmux show-environment -g`): no tmux binary on the non-login `PATH`; tmux sockets
  exist but the server's env was not readable.
- Environ of the `#1116` Cursor node process (`Permission denied`).
- Shell init of the Cursor agent's own shell snapshot (not located); the `.bashrc` mechanism is inferred from
  22 processes that carry the exact value with an empty `XDG_RUNTIME_DIR`.
- Pre-06:30 daemon fetch authentication (the open question above).
