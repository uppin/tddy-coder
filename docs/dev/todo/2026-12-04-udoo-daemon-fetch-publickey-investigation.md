# 2026-12-04 — udoo: the daemon's worktree-setup `git fetch` fails with `Permission denied (publickey)`

**Category:** Investigation (bug: root cause, contributing defects, visibility gaps, fix options)
**Source:** read-only inspection of `mantas-udoo-ros` (`ssh mantas@10.4.66.10`) on 2026-12-04 08:20–08:30
EET, plus this repo at `fd2b5c133`. Builds on draft PR #1118
(`docs/dev/todo/2026-12-04-udoo-ssh-agent-socket-investigation.md` on `investigate/udoo-ssh-agent-socket`)
and resolves the open question it left: *why fetches worked until 06:22*. Nothing on the host was changed.
All times are host time (EET, UTC+2).

## Summary

| Question | Answer |
| --- | --- |
| Why did every session start fail at worktree setup? | The daemon's `git fetch origin` went over **SSH**, and the daemon has **no ssh-agent**. `~/.ssh/id_rsa`, the only key GitHub accepts, is passphrase-protected, so non-interactive ssh offers it, GitHub accepts it, the client cannot sign, and the result is `Permission denied (publickey)`. |
| Why did it work until 06:22 and break at 06:30? | **At 06:26:13 a Cursor agent session switched `origin` from `https://github.com/uppin/tddy-coder.git` to `git@github.com:uppin/tddy-coder.git`**, because its user asked it to (`change the remote to use git url`, 06:26). The repo is **public**, so before 06:26 the daemon fetched anonymously over HTTPS and needed no credential. Afterwards every fetch needed an SSH key. |
| Why did `ssh-add` plus a supervisor restart not help? | The daemon never reads that agent. A supervisor-started daemon has no `SSH_AUTH_SOCK` (it was not started from a login). The restart (08:10) gave it the same agent-less environment and re-locked the credential vault. |
| Is it still broken? | **No, as of 08:27:48.** Someone else (a session brief now says *"never change the repo's remote URLs"*) set `origin` back to HTTPS for **both** fetch and push. A fetch in the daemon's environment succeeds. The underlying defect remains: the daemon cannot use an SSH remote unless its own environment, or `git.ssh_command`, supplies an agent. |
| Is this a regression from #1068 / #1102 / #1104 or the 07:59 reinstall? | **No.** The trigger was a repo config edit at 06:26. The daemon code that inherits an agent-less environment has been that way all along (see *Code*). The 07:59 binaries behave the same (failure at 08:11:30). |

## Timeline (evidence)

| Time | Event | Evidence |
| --- | --- | --- |
| Nov 16 → Dec 4 05:37 | Every fetch into this repo went over HTTPS | Every non-empty `FETCH_HEAD` under `/home/mantas/Code/tddy-coder/.git/worktrees/*/` reads `… of https://github.com/uppin/tddy-coder` (newest `feature-pr-groups-group-rows`, 05:37:44) |
| 05:42:11, 06:22:58 | Daemon `resolve_default_integration_base_ref_with_remote` + `fetch_integration_base` succeed | `/var/log/tddy-daemon/daemon.2026-12-04T07-59-40` lines 3095317–3095323, 3107992–3107996 |
| **06:26** | User prompt in Cursor session `40172215…` (worktree `feature/snapshot/desktop-linux`, PR #1116): *"change the remote to use git url"* | `~/.cursor/projects/mnt-data-mantas-Code-tddy-coder-worktrees-feature-snapshot-desktop-linux/agent-transcripts/40172215-dbc5-4bf7-a194-7110613c377b/….jsonl` line 38 (`<timestamp>Friday, Dec 4, 2026, 6:26 AM`) |
| **06:26:13** | The agent runs `git remote set-url origin git@github.com:uppin/tddy-coder.git && git remote set-url --push origin git@github.com:uppin/tddy-coder.git` | Same transcript line 39 (*"Switch origin to SSH URL"*). `.git/config` mtime **06:26:13.33** (the shared common dir, so it affects the daemon and every worktree) |
| 06:27–06:28 | The same session then asks *"how to fix the SSH agent?"* and runs `export SSH_AUTH_SOCK=/run/user/$(id -u)/ssh-agent.socket` (fixes the agent's own shell only) | transcript lines 41–45 |
| 06:30:10 | First daemon failure (`GetWorktreeSyncState`), then `start_cli_harness_session: create worktree failed` at 06:30:16 | daemon log line 3110916, 3110971 |
| 06:30 → 07:49 | 20 more failures, all the same; also start failures at 07:08:41 | 22 `publickey` lines in `daemon.2026-12-04T07-59-40` |
| 07:59:36 | New binaries installed under `/usr/local/bin/tddy-*`; daemon restarted 07:59:40 and 07:59:41 | `ls -l --time-style=full-iso`; rotated log files |
| 08:00–08:08 | 4 more failures on the new binaries | `daemon.2026-12-04T08-10-06` lines 534, 1170, 2402, 3272 |
| 08:10:05 | Operator restarts `tddy-supervisor` (after `ssh-add`); daemon pid **2388501** | `ps -o lstart` |
| 08:11:30 | Start still fails, same error | `/var/log/tddy-daemon/daemon` line 687 |
| **08:27:48** | `origin` set back to `https://github.com/uppin/tddy-coder.git` (fetch **and** push) by another session | `.git/config` mtime 08:27:48.88. Cursor transcript `dd57bf0b…` (#1106 worktree) carries a brief: *"never change the repo's remote URLs … the .git config is shared with the daemon and other sessions"* |

## Host facts (08:23–08:28, read-only)

**Units and config.**
- `tddy-supervisor.service`: `ExecStart=/usr/local/bin/tddy-supervisor -c /etc/tddy/supervisor.yaml`, `User=root`,
  no `Environment=`. Drop-in `limits.conf` only sets `LimitNOFILE`.
- `/etc/tddy/supervisor.yaml` (2026-10-27): one service, `tddy-daemon`, `user: mantas`, `group: mantas`, **no
  `env:`**, no `spawn_policy`.
- `/etc/tddy/daemon.yaml` (2026-11-10): **no `git:` section**, so `git.ssh_command` is unset and no
  `GIT_SSH_COMMAND` is applied. Secrets redacted, nothing else relevant.

**Daemon process** (pid 2388501, started 08:10:05, uid/gid 1000 `mantas`): its startup environ is
`HOME=/home/mantas INVOCATION_ID JOURNAL_STREAM LANG=en_US.UTF-8 LISTEN_FDNAMES LISTEN_FDS LISTEN_PID LOGNAME=mantas
MEMORY_PRESSURE_* PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/snap/bin SHELL SYSTEMD_EXEC_PID
TDDY_SUPERVISOR_SOCKET USER=mantas`. **No `SSH_*`, no `XDG_*`.** It runs as `mantas`, so it *can* open
`/run/user/1000/ssh-agent.socket` (`mantas mantas 600`, dir `700`), but nothing points it there.

**Agent.** `/run/user/1000/ssh-agent.socket` (`ssh-agent.service` user unit, up since 2026-11-26 18:53) holds
`RSA SHA256:xuEu/Y9t… ~/.ssh/id_rsa` and `ED25519 SHA256:dXxE8rjX…`. The user manager's exported
`SSH_AUTH_SOCK` is a different agent, `/run/user/1000/gnupg/S.gpg-agent.ssh` (no identities, see #1118).

**ssh to GitHub as `mantas`:**

| Environment | Result |
| --- | --- |
| `SSH_AUTH_SOCK=/run/user/1000/ssh-agent.socket` | `Hi mantasindrasius! You've successfully authenticated` |
| no `SSH_AUTH_SOCK` (`env -i HOME PATH`) | `Offering public key: ~/.ssh/id_rsa … explicit` → `Server accepts key` → **`Permission denied (publickey)`** (encrypted key, `BatchMode`, cannot sign) |

**`~/.ssh/config`** (2026-12-01): `Host *` → `AddKeysToAgent yes`, `IdentityFile ~/.ssh/id_rsa`. No `Host github.com`,
no `IdentityAgent`, no `ControlMaster`. **`~/.gitconfig`**: credential helper `!/usr/bin/gh auth git-credential` for
`https://github.com` only. Repo-local config: no `core.sshCommand`, no `url.*.insteadOf`.

**Daemon-environment reproduction** (`env -i` with the daemon's exact variables and `GIT_TERMINAL_PROMPT=0`,
`git ls-remote`, which writes nothing). It ran after the 08:27:48 revert, so `origin` was HTTPS again:

| Variant | Result |
| --- | --- |
| `origin` (HTTPS again) | ✅ `fd2b5c13… refs/heads/master` |
| explicit `https://github.com/uppin/tddy-coder.git` | ✅ |
| `GIT_SSH_COMMAND="ssh -o BatchMode=yes -o IdentityAgent=/run/user/%i/ssh-agent.socket"` | ✅ |
| `SSH_AUTH_SOCK=/run/user/1000/ssh-agent.socket` | ✅ |

The agent-less SSH case is the `ssh -T` row above: it fails.

**The exact command that failed.** For a start it was `git fetch origin` from
`resolve_default_integration_base_ref_with_remote` (`fetching origin repo=/home/mantas/Code/tddy-coder` at
08:11:29.872, error 08:11:30.781). For the inspector poll it was `git fetch --quiet origin`
(`GetWorktreeSyncState`). Both run in `/home/mantas/Code/tddy-coder` with the daemon's environment and only
`GIT_TERMINAL_PROMPT=0` added.

## Root cause and contributing defects

**Root cause (trigger).** The shared repo's `origin` was switched to an SSH URL (06:26:13) on a host whose
daemon has no agent. Over HTTPS the public repo needed no credential at all, which is why the agent-less daemon
had worked for weeks.

**Contributing defect 1: no daemon git network call locates an agent.** Every daemon-side `git fetch`/`push`
inherits the daemon's environment. The only agent lookup in the codebase (`WellKnownAgentSockets`) is used by the
clone path and the host-tooling probe, never by fetch/push. A supervisor-started daemon (the supported
`./install --systemd` deployment) never has `SSH_AUTH_SOCK`, so **any SSH remote with an agent-only key breaks
every session start on such a host**.

**Contributing defect 2: the HTTPS token is used for push only, and SSH remotes bypass it.**
`session_git_ops/run.rs:79-104` gives git the account token through a per-command credential helper
(`CREDENTIAL_HELPER`, `:18-19`) for `push` only (`:156-158`), and only when the URL is HTTPS. Fetches get no
credential at all: a **private** HTTPS repo would fail the same way unless the host's global `gh auth
git-credential` happens to cover it, as it does on udoo. On an SSH remote the token is never consulted.

**Contributing defect 3: the repo `.git/config` is shared, mutable state.** Agents running in worktrees edit the
common-dir config, which the daemon reads for every start. Nothing records or surfaces such an edit. The #1116
session's *real* goal was pushing `.github/workflows/*` (its OAuth token lacks the `workflow` scope, transcript
`40172215…`); switching the shared remote was its workaround.

**Contributing defect 4 (host, from #1118): sessions' `SSH_AUTH_SOCK` is wrong.** `~/.bashrc:126` exports
`$XDG_RUNTIME_DIR/ssh-agent.socket`, which is `/ssh-agent.socket` inside a session. So once the remote was SSH, agent pushes
from sessions failed too. That is why the #1116 session ran `export SSH_AUTH_SOCK=…` by hand.

## Code: every daemon git network call

| Call | Where | Env / agent | Notes |
| --- | --- | --- | --- |
| Start: `git fetch <remote>` (resolve default base) | `packages/tddy-git/src/remote.rs:285-305` (called from `tddy-session-worktree/src/worktree.rs:205-224` → `tddy-session-split/src/service_util.rs:204-216`) | `git_remote_command` (`remote.rs:41-50`): inherits env, `GIT_TERMINAL_PROMPT=0`, stdin null, `GIT_SSH_COMMAND` only if `git.ssh_command` set. **No agent lookup.** | stderr **not trimmed** (`:303-304`); this is the failing call |
| Start: `git fetch <remote> <branch>` | `remote.rs:113-141` (`fetch_integration_base`; `worktree.rs:146,365`) | same | runs right after the above, so a start fetches the whole remote and then fetches it again |
| Start on selected branch | `remote.rs:153-190` (`fetch_selected_branch_before_checkout`; `worktree.rs:89,299`) | same | a failed fetch is logged at **debug** only, then ignored if the branch resolves locally |
| Chain base fetch | `remote.rs:53-84` | same | stderr untrimmed (`:77`) |
| Push new branch | `remote.rs:214-236` | same | |
| Project registry base resolve | `tddy-projects/src/project_storage.rs:394` | same | |
| Inspector sync (`GetWorktreeSyncState`, `PullWorktree`) | `tddy-worktree-service/src/worktree_sync.rs:89-96` (`run_git`), `:176-183` (`fetch_upstream`) | inherits env, `GIT_TERMINAL_PROMPT=0`; **ignores `git.ssh_command`**, stdin not nulled | polled while an inspector is open, so it fails every few minutes |
| Home worktree / base freshness | `tddy-worktree-service/src/home_worktree.rs:175-184` (`fetch_ref`), `:193-208` (`git`); `base_freshness.rs:51,57` | inherits env; **ignores `git.ssh_command`; no `GIT_TERMINAL_PROMPT=0`, stdin not nulled** (can prompt/hang on an HTTPS credential ask) | |
| Session git ops (UI push) | `tddy-worktree-service/src/session_git_ops/run.rs:79-104`, `:156-158` | inherits env + per-command token helper (HTTPS only); **ignores `git.ssh_command`** | |
| Work-queue pull base | `tddy-work-queue/src/git_ops.rs:3-15` (`run_git`), `:151-165` (`fetch_ref`) | inherits env; **no `GIT_TERMINAL_PROMPT=0`; ignores `git.ssh_command`** | |
| Work-queue engine fetch | `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work/queue_ports.rs:89` via `git_work.rs:81-97` | inherits env, `GIT_TERMINAL_PROMPT=0`; **ignores `git.ssh_command`** | |
| Clone (contrast) | `tddy-agent-launch/src/clone_planner.rs:120` (`agents: WellKnownAgentSockets`) → `tddy-spawn/src/clone_env.rs:45-48,117` (exports `SSH_AUTH_SOCK`) → `tddy-git-clone/src/main.rs:124` | **resolves the user's agent** via `tddy-host-service/src/ssh_agent.rs:447-503`, and uses askpass/`tddy-remote-git-repo` | the only daemon git path that works on an agent-only SSH key |
| Session mirror / agent clone WIP fetch | `tddy-session-sync/src/sync/git.rs:115`; `tddy-session-agents/src/session_agent_clone.rs:954` | transport env / facilitator `ssh_command` | fetches from the facilitator or a local path, not GitHub: **not affected** |

**`git.ssh_command`** is applied only through `git_remote_command`: `tddy-daemon/src/main.rs:78` and
`tddy-desktop/src-tauri/src/lib.rs:104` call `set_git_ssh_command`. The schema is at
`tddy-daemon-kernel/src/config/sections.rs:65-77`. Its doc says "the daemon's `git fetch` calls", but in practice the 5
other runners above never see it. On udoo it is unset anyway.

**`tddy-askpass` / `tddy-remote-git-repo`** apply only to the clone path (`clone_planner.rs`,
`clone_ssh_env.rs:73-84`, `svc_ensure_project_available_for_start.rs:216-227`). Neither is involved in a
worktree-setup fetch. Even with askpass wired in, a headless daemon could not answer a passphrase prompt; the
working answer is an agent.

**`WellKnownAgentSockets` caveat for reuse.** It returns the daemon's own `SSH_AUTH_SOCK` if it exists, else the
**first existing** socket of `/run/user/<uid>/{ssh-agent.socket, gnupg/S.gpg-agent.ssh, keyring/ssh}`
(`ssh_agent.rs:478-503`). It does not check that the agent holds a key. On udoo the first candidate is the right one;
on a host where only an empty gpg-agent socket exists ahead of a loaded one, it would pick the empty one.

**Where errors lose their cause:**
- `remote.rs:303-304` and `:77`, `:134`: stderr goes into the error **untrimmed and multi-line**. The logger writes
  the continuation lines (`fatal: Could not read from remote repository.` / `Please make sure you have the
  correct access rights`) as **separate, unprefixed lines** with no timestamp or target, so grepping for the error
  shows half of it.
- No error names the **URL/transport** (`git@github.com:…` vs `https://…`), the **agent socket** used (or
  "none"), or **which step** of worktree setup failed (default-base resolve vs base fetch vs branch fetch).
  `service_util.rs:214` only prefixes `worktree setup failed:`.
- `fetch_selected_branch_before_checkout` (`remote.rs:178-186`) logs a failed fetch at **debug** and continues.
  A start can silently run on a stale branch.
- The real git stderr is logged at `debug` only (`remote.rs:73-76,130-133`). At the configured `info` level it
  shows up only inside the propagated error string.

## Missing visibility

What would have made this obvious in minutes:

1. **The remote URL and transport in every fetch/push error and its `info` start line.** For example
   `fetching origin (ssh git@github.com:uppin/tddy-coder.git, agent: none) repo=…`. The 06:30 log would then
   have shown `ssh`, and the 06:22 log `https`. Put it in `git_remote_command`'s callers (`remote.rs`) and in
   `worktree_sync::failed`.
2. **The agent decision at startup and per SSH fetch.** For example `daemon git ssh: GIT_SSH_COMMAND=<unset>,
   SSH_AUTH_SOCK=<unset>, located agent=/run/user/1000/ssh-agent.socket (2 identities)`. Log it once at daemon
   start (`tddy-daemon/src/main.rs` next to `set_git_ssh_command`) and on the first SSH-transport failure.
   The host-tooling probe (`tddy-host-service/src/host_tooling/readings.rs:29`) already reads the agent over
   the wire; reuse it.
3. **A classified, single-line error.** Trim and join stderr, and map `Permission denied (publickey)` to an error
   kind such as *"SSH auth failed for git@github.com: the daemon has no ssh-agent (SSH_AUTH_SOCK unset); set
   git.ssh_command or use an HTTPS remote"*. Surface it to the web client on the failed start, not only in the log.
4. **Change detection on the shared repo config.** Log when `remote.<name>.url` differs from the value seen at the
   previous fetch (`origin URL changed: https://… → git@…`). That single line would have named the 06:26 change.
5. **Dates in log timestamps.** `tddy-log/src/log_backend.rs:428` formats `{timestamp}` as `%H:%M:%S%.3f`, and
   rotation happens only at startup. The rotated udoo log is **472 MB spanning 2026-11-25 → 12-04 with time-only
   stamps**, so "06:30" is ambiguous across 9 days. Use a full date-time (or offer `{datetime}`), and consider
   size or daily rotation.
6. **Repeated-failure surfacing.** `GetWorktreeSyncState` failed 20+ times at `ERROR` with no host-level
   condition. A per-repo "remote unreachable since 06:30" health item (the host-tooling readings) would show it
   in the UI.

## Fix options (none applied; ranked)

**Operator-side (udoo), now.** The repo is already back on HTTPS, so starts work. To keep SSH *push* without
breaking the daemon:

1. ⭐ **Fetch over HTTPS, push over SSH.** Run `git remote set-url origin https://github.com/uppin/tddy-coder.git` and
   `git remote set-url --push origin git@github.com:uppin/tddy-coder.git`. The daemon's fetches stay
   anonymous (public repo). No restart, so no vault re-lock. Pushes then need an agent, which affects sessions (needs
   option 2 or the #1118 `.bashrc` fix) and the daemon's UI push (`session_git_ops`). Only do this if the
   `workflow`-scope reason for SSH push still applies. Otherwise leave both on HTTPS, as now.
2. ⭐ **Pin the agent for GitHub in `~/.ssh/config`**: `Host github.com` → `IdentityAgent /run/user/%i/ssh-agent.socket`.
   This covers the daemon **and** every session (it overrides the broken `/ssh-agent.socket` from `.bashrc`)
   with no restart and no vault re-lock. Verified equivalent: the `IdentityAgent` variant of the reproduction
   above succeeds. Caveat: after a host reboot the agent is empty until someone runs `ssh-add` (the key is
   encrypted), and every git-over-SSH call fails until then.
3. `git.ssh_command: "ssh -o BatchMode=yes -o IdentityAgent=/run/user/1000/ssh-agent.socket"` in
   `/etc/tddy/daemon.yaml`. This needs a daemon restart (re-locks the vault, operator re-signs in) and covers only
   `git_remote_command` callers, **not** the inspector sync, home worktree, work-queue or UI push paths
   (defect 1 table).
4. `env: {SSH_AUTH_SOCK: /run/user/1000/ssh-agent.socket}` on the daemon service in `supervisor.yaml`. This also needs a restart.
   It covers every runner (all inherit env) but hard-codes a per-user path into the system config.
5. Fix `~/.bashrc:126` as in #1118 (guard on `XDG_RUNTIME_DIR` / socket existence). This fixes sessions, not the daemon.

**Code changes (product), ranked:**

1. **One daemon git runner for every remote operation.** Fold the 6 runners above (`remote.rs`
   `git_remote_command`, `worktree_sync::run_git`, `home_worktree::git`, `session_git_ops::Git`,
   `work-queue git_ops::run_git`, `git_work::git`) into one `tddy-git` builder. It always nulls stdin, sets
   `GIT_TERMINAL_PROMPT=0`, applies `git.ssh_command`, resolves the agent (below) and renders a uniform,
   classified error (visibility items 1–3). This removes the class of bug, not just this instance.
2. **Resolve the daemon user's agent for SSH remotes** with `WellKnownAgentSockets` (as the clone path does) when
   neither `git.ssh_command` nor `SSH_AUTH_SOCK` is set, and **prefer a socket that holds identities** (fix the
   first-existing-socket caveat). Not a silent fallback: log the chosen socket (visibility 2). Per CLAUDE.md,
   adding this resolution order needs the developer's explicit consent.
3. **Use the account token for HTTPS fetches too**, not just push (`session_git_ops` already has the
   per-command helper). That way a private HTTPS repo works on a daemon with no host `gh` login. Optionally offer
   a per-project "fetch over HTTPS" rewrite (`-c url.https://github.com/.insteadOf=git@github.com:` scoped to the
   daemon's fetch) for GitHub remotes, so the daemon's fetches never depend on SSH. This is a behaviour change:
   ask first.
4. **Detect and surface remote URL changes** on the shared repo config (visibility 4). Consider warning agents in
   the session prompt not to edit the shared remote (the #1106 brief now does this by hand).
5. **Dated log timestamps** (visibility 5): `tddy-log/src/log_backend.rs:428`.
6. Drop the duplicate fetch at start: `resolve_default_integration_base_ref_with_remote` fetches the whole remote,
   then `fetch_integration_base` fetches the branch again (`worktree.rs:146/365`).

## Related: restart re-locks the credential vault

By design: the vault's data key and a pending sign-in token are held in memory only
(`tddy_daemon::auth` startup lines: pending-login TTL 600 s, open-vault idle TTL 604800 s). A daemon restart drops
them, so the operator must sign in again. That makes every restart-requiring fix above (operator 3/4) costlier
than the no-restart ones (operator 1/2). It is not a defect in this incident, but restarting "to pick up an
agent" never helps here, because the supervisor gives the daemon no agent anyway.

## Not checked

- Whether the #1116 session's SSH pushes after 06:28 succeeded (its shell had the right `SSH_AUTH_SOCK`); this does not bear on the daemon.
- The environ of a live failing `git fetch` child (short-lived). The reproduction under the daemon's exact
  environment stands in for it.
- Which session or person made the 08:27:48 revert. Only the timing and the #1106 brief's wording were seen.
