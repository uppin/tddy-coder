# Audit: daemon work done on behalf of a user

Date: 2026-12-22. Code read at `d8b5b835a` (master was at `62d3ef838`; the three newer commits are web and session-list work). Read-only: nothing was changed in the repo or on radxa.

## Summary

1. **No per-user binary has existed, as far as the history shows.** The process the operator probably remembers is the *spawn worker* (#76, 2026-03-21). It is a fork of the daemon that keeps the daemon's own account and becomes the user once per child. It is still used on unsupervised hosts and is deliberately not started on supervised ones.
2. **The reroute through the supervisor covers starts, resumes, tabs and probes.** Most git and file work outside those paths still runs inside the daemon, as `tddy`. `ListProjectBranches` is one of about 20 broken groups.
3. **The most serious case is not git.** For an unsandboxed workspace session, `ExecuteTool` runs `Shell`, `Read` and `Write` inside the daemon process. An agent's shell command therefore runs as `tddy`, the account that owns the daemon's data directory, instead of as the user.
4. **A per-user service is worth building, but not for "everything".** Git, files, tools, language servers and outbound ssh should move. Vaults, LiveKit, the registry, session spawns and PTYs should stay where they are.
5. **Do not apply the `safe.directory` command from my earlier radxa report as the fix.** It makes reads pass, leaves writes failing, and lets git act on a user's repository config as `tddy` (see Part 3, *safe.directory*).

### How sure each claim is

- **Observed on radxa**: run or read there today.
- **From code**: the path was read and has no user routing, but the failure was not triggered.
- In the tables, **BROKEN** is "from code" unless marked *observed*.

Observed on radxa:

| Check | Result |
|---|---|
| `git branch -r`, `worktree list`, `rev-parse`, `status` as `tddy` in `workspace-01a29efe` | all four refused: *dubious ownership* |
| `tddy` writing to that worktree | not permitted |
| `mantas` writing to `/var/lib/tddy/.tddy/sessions` or to either session directory in it | not permitted (`tddy:tddy 0755`) |
| `/home/mantas` | `0755`, so `exists()` checks pass here; they would fail on a `0700` home |
| `/run/user/1002` | `0700 mantas` |
| Supervisor `exec_roots` | `/usr/local/bin`, git, ssh-add, ssh-keygen, `/usr/bin/dash` |

---

## Part 1. Inventory

Routes used below:

- **in-process**: the daemon does it itself, as `tddy`.
- **brokered**: `tddy-supervisor` starts it as the user (`OsUserShell`, `BackendUserRunner`, `SpawnSession`, `SpawnPty`, `SpawnRelayed`, `SpawnStreamed`).
- **setpriv / setuid**: the daemon changes user itself. Works only for a root daemon.
- **worker**: the forked spawn worker (unsupervised hosts only).
- **user socket**: the user's process connects to the daemon at `/run/tddy-users/<user>/daemon.sock`.

"Breaks?" means: when the daemon's user is not the session's OS user, on a supervised host.

### 1a. Git

| Operation | Code | Route today | Breaks? |
|---|---|---|---|
| `ListProjectBranches`, and `DescribeSessionStartOptions` which calls it | `tddy-daemon-rpc/src/project/coordinate_handlers.rs:425` → `tddy-git/src/remote.rs:582` | in-process | **BROKEN** (*observed*) |
| Default remote shown by `ListProjects`, `CreateProject`, `AddProjectToHost`, `SetProjectDefaultBranch` | `project/entries.rs:43` → `tddy-projects/src/project_storage/git_refs.rs:15` | in-process | **Degraded silently**: detection fails, then the configured name or an empty string is used |
| Start: repo exists, base ref, fetch, worktree add, push branch | `tddy-session-split/src/service_util.rs`, `tddy-git/src/as_user_worktree.rs` | brokered | OK (*observed*: `workspace-01a29efe` is owned by `mantas`) |
| Start: base-ref chain check, reused-checkout check | `tddy-agent-launch/src/svc_pr_status_for_caller.rs:60,461` | in-process | **BROKEN** |
| Cancelled start: delete branch | `tddy-agent-launch/src/start_cut_branch.rs` | brokered | OK |
| Cancelled start: remove worktree | `tddy-agent-launch/src/start_task.rs` → `tddy-session-activity/src/session_deletion.rs:400` | in-process | **BROKEN** (known todo, 2026-12-21) |
| Close session: status, diff, remove worktree | `tddy-session-lifecycle/src/connection_service/svc_close_session.rs:172`, `svc_close_session/worktree_reads.rs:46`, `close_task.rs:428` | in-process | **BROKEN** (known todo, 2026-12-21) |
| Delete session: remove worktree, prune | `session_deletion.rs:379-510` | in-process | **BROKEN and misreported**: the fallback discards the `remove_dir_all` result and logs "removed session worktree" |
| Agent clone: `worktree add` | `tddy-session-split/src/workspace_session.rs:372` | in-process | **BROKEN** (known todo; needs a layout decision) |
| Agent clone: mirror sync | `tddy-session-agents/src/session_agent_clone.rs:1141`, `tddy-session-sync/src/mirror.rs:258` | in-process | **BROKEN** (same todo) |
| Worktrees screen: list, stats, remove, clean, restore | `tddy-worktree-service/src/service.rs:213-344,504`, `worktrees.rs`, `worktree_measurement.rs` | in-process | **BROKEN** |
| Inspector: sync state, pull, push | `tddy-worktree-service/src/worktree_sync.rs`, `service/inspector.rs` | in-process | **BROKEN** |
| Project-home git tools: commit, push, rebase, stash, reset | `tddy-worktree-service/src/session_git_ops.rs`, `session_git_ops/run.rs:80` | in-process | **BROKEN** |
| Project-home worktree lifecycle and diff | `tddy-daemon-rpc/src/exec_tool/project_home/lifecycle.rs:187,214`, `tddy-tool-engine/src/project_home_diff.rs:39` | in-process | **BROKEN** |
| Work queue / PR stacks: fetch, rebase, merge, force-push, base sync, branch reads | `tddy-work-queue/src/git_ops.rs`, `chain_health_reads.rs:69`, `item_ops/*`, `tddy-daemon-rpc/src/work_queue/*`, `exec_tool/work_item_git_tools/*`, `tddy-session-worktree/src/base_sync.rs:296` | in-process | **BROKEN** |
| Serve a project as a git remote (`RemoteGitService`) | `tddy-worktree-service/src/remote_git_service/request.rs:135`, `child_relay.rs:49` | setpriv | **BROKEN**: an unprivileged daemon cannot use `setpriv`, and this path has no supervisor branch |
| Clone a project | `tddy-agent-launch/src/clone_backend.rs`, `coordinate_handlers.rs:44`, `tddy-spawn/src/supervisor_spawn.rs` | brokered (`SpawnStreamed` running `tddy-git-clone`); worker when unsupervised | OK |

### 1b. Files and agent tools

| Operation | Code | Route today | Breaks? |
|---|---|---|---|
| `ExecuteTool` `Shell` on an unsandboxed workspace session | `tddy-daemon-rpc/src/exec_tool/ports.rs:445` → `tddy-session-lifecycle/src/connection_service/local_exec_tools.rs` (`route_tool`, `HostWorktree`) → `tddy-tool-engine/src/lib.rs:226`, `contained_shell.rs:84` | in-process | **BROKEN and a security problem**: runs as `tddy` |
| `Read`, `Write`, `StrReplace`, `Delete`, `Glob`, `Grep` | `tddy-tool-engine/src/lib.rs:237-243` (`DiskFs`), `search_tools.rs:58` | in-process | Reads work where the files are world-readable; **writes BROKEN** |
| Conversation (subagent) worktrees | `tddy-subagent-worktree/src/git.rs:61` | in-process | **BROKEN** |
| Code pane: list and read files | `tddy-worktree-service/src/worktree_files.rs:460-516` | in-process | **BROKEN** (uses `git ls-files` / `check-ignore`) |
| Host documents, attachments from a repo | `tddy-session-files/src/host_documents.rs:285` | in-process | **BROKEN** where git listing is used |
| LSP tools, rust-analyzer, `tddy-index-daemon` | `tddy-lsp/src/server_body.rs:101`, `tddy-daemon/src/index_daemon_body.rs:68` | in-process child | **BROKEN or degraded**: cannot write `target/`; runs project build scripts as `tddy` |
| Semantic index | `tddy-session-split/src/service_util.rs:38` | in-process | Works only on world-readable trees; writes to the daemon's session directory |
| Session actions pipeline | `tddy-session-actions/src/session_action_pipeline/spawn.rs:36,168,276` | in-process in whichever process hosts it | **Not traced**: `tddy-coder` hosts it as the user; I did not confirm a daemon caller |
| Agent hooks prep, launch slot files | `tddy-agent-launch/src/session_hooks_worktree.rs`, `cli_agent_steps/host_launch_slots.rs` | brokered | OK |
| Private key read and listing | `tddy-host-service/src/host_private_key.rs` | brokered | OK |
| `~/.tddy/config.yaml` (`spawn_path_extra`) | `tddy-daemon-kernel/src/user_paths.rs:105` | in-process | **Degraded silently** on a `0700` home: logged, then ignored |

### 1c. Session directory and logs

Every session directory is under the daemon's data directory (`sessions_base_for_user` returns it), created by `tddy`.

| Operation | Code | Breaks? |
|---|---|---|
| Daemon's own record: `.session.yaml`, `changeset.yaml`, task logs | many | OK; this is the daemon's data |
| Tool session: `tddy-coder` runs as the user and is told to write its session and logs there | `tddy-spawn/src/spawner.rs:317,934,987` | **BROKEN**: the user cannot write there, and I found no code that grants it |
| Agent def and provider route files handed to the user | `spawner.rs:816-862` | **BROKEN**: `chown` to the user is refused, so the spawn fails |
| `agent-session-token` (`0600`, `tddy`) read by the user's `tddy-tools` | `tddy-agent-launch/src/agent_token_renewal.rs:44`, `tddy-session-tool-client/src/session_token.rs:51` | **Degraded**: unreadable, logs a warning, uses the token from the environment |

### 1d. Credentials, ssh and probes

| Operation | Code | Route today | Breaks? |
|---|---|---|---|
| `git config`, `gh auth status`, coder CLI and model probes | `tddy-host-service/src/host_tooling*`, `tddy-daemon-rpc/src/catalog/ports.rs:134` | brokered | OK |
| ssh-agent: find socket, list keys | `tddy-host-service/src/ssh_agent.rs:535`, `ssh_agent/brokered.rs` | brokered | OK |
| ssh-agent: load a key during clone or start | `tddy-ssh-key` over `OsUserShell` | brokered | OK |
| ssh-agent: **Add key** on the Hosts screen | `tddy-host-service/src/ssh_agent_add.rs:61` | in-process connect | **BROKEN**: finds the socket, may not open it (known todo, 2026-09-06) |
| `gh` token for a tool session | `svc_host_builders.rs:85` | brokered | OK |
| `gh` for a session's acting identity, and for Telegram starts | `tddy-agent-launch/src/session_acting_identity.rs:210`, `tddy-telegram-control/.../workflow_spawn.rs:224` | setuid, no runner attached | **BROKEN** |
| `gh stack` membership | `tddy-daemon-rpc/src/work_queue/lineage.rs:167` | in-process | **Degraded silently**: runs in the user's repo as `tddy`; a failure only drops the annotation |
| Vault accounts, GitHub OAuth | `tddy-credentials`, `tddy-daemon-auth` | in-process | OK; this is the daemon's data |
| ssh to an ssh-config target | `tddy-remote-shell/src/ssh.rs:84` (`SshShell::new` at 6+ sites) | in-process | **BROKEN**: uses `tddy`'s `~/.ssh` and agent, though the host list is read as the user |
| `codex login` retry | `tddy-agent-backend/src/adapters/codex_acp_login.rs` | in-process | **BROKEN** (known todo, 2026-11-09) |

### 1e. Processes, terminals and desktops

| Operation | Code | Route today | Breaks? |
|---|---|---|---|
| Tool session spawn | `tddy-agent-launch/src/tool_session_spawn.rs:182`, Telegram `workflow_spawn.rs:276` | brokered (`SpawnSession`) | Spawn OK; see 1c for its directory |
| CLI agent main PTY, shell tabs, agent tabs | `tddy-cli-sessions/src/cli_session_manager/pty_spawn.rs:197` | brokered (`SpawnPty`) | OK (#1253, #1289) |
| tmux: list, create, attach, pane env | `tddy-cli-sessions/src/tmux.rs:414`, `tmux/pane_env.rs` | brokered | OK |
| Minting a conversation | `tddy-agent-launch/src/cli_agent_steps/conversation.rs` | brokered | OK (#1288) |
| ACP coding agents | `tddy-session-lifecycle/src/coding_agent_launcher.rs:351` | brokered (`SpawnRelayed`) | OK |
| Sandboxed sessions, tool jails, sandboxed tabs | `tddy-daemon-sandbox/src/runner_spawn.rs:112` | in-process | **Wrong user**: the jail runs as `tddy`; `SpawnSandbox` exists in the supervisor but production code does not call it |
| Signals: tool process tab | `tddy-agent-launch/src/tool_process_tab.rs:108` | brokered | OK |
| Signals: other sessions, terminate, tmux agent end | `svc_signal_session.rs:94`, `terminate_task.rs:482`, `tmux_agent_end.rs:88` | in-process `kill` | **BROKEN**: refused with `EPERM`. `svc_signal_session` and `terminate_task` also read that refusal as "not alive" |
| Interactive command as the user | `os_user_shell.rs:522` | `sudo -u` | Latent: no daemon-host caller today (known todo) |
| x11vnc screen sharing | `tddy-screen-sharing/src/x11vnc.rs:100` | in-process | **BROKEN** for a user's X display |
| VMs, docker, qemu images | `tddy-vm` | in-process | OK; host resources, not a user's |

### 1f. Calls from the user to the daemon

Hook reports, `tddy-tools` calls, `notify`, `github_token` and `spawn_conversation` use the user socket (`tddy-agent-launch/src/host_session_socket.rs`, `tddy-daemon-kernel/src/agent_tool_sockets.rs`). The daemon process serves it. This direction works. It does not let the daemon act as the user.

### Why these keep appearing

`tddy-worktree-service`, `tddy-work-queue`, `tddy-tool-engine` and `tddy-session-worktree` contain no supervisor routing at all. Their functions take a path and no OS user, so a caller cannot get it right. The only guard against new cases, `tddy-agent-launch/tests/user_session_spawn_guard.rs`, covers that one crate.

---

## Part 2. Archaeology

**Verdict: superseded, not lost.** What existed was a helper process for spawning. It was replaced on supervised hosts by design.

| Date | Change | What it did |
|---|---|---|
| 2026-03-20 | #74 `037b1cf91` | First `tddy-daemon`. The PRD specifies a root daemon that does fork + setuid per spawn. No per-user process is mentioned |
| 2026-03-21 | #76 `30a22bd4c` | **Spawn worker**: one child forked before tokio starts, because `fork` in a threaded process can deadlock. It inherits the daemon's account |
| 2026-03-21 | #77 `8eec7f066` | The worker gains `Clone` ("clone-as-user") |
| 2026-08-13 | #381 `c00797791` | `tddy-supervisor`. The daemon becomes unprivileged; spawns and clones go to the supervisor |
| 2026-10-24/25 | #735, #736 | Worker serves requests concurrently; the daemon learns it is supervised from `TDDY_SUPERVISOR_SOCKET` |
| 2026-11-09/10 | #834, #859 | Per-user **sockets**, served by the daemon |
| 2026-11-10 | #865 | `tddy-git-clone`: a separate binary that runs as the user, for one clone, then exits |
| 2026-12-10 | #1202–#1208 | Probes brokered; `/bin/sh` allowed in `exec_roots` |
| 2026-12-19 | #1241, #1250–#1253 | Start-time git and PTYs brokered |
| 2026-12-21/22 | #1286–#1289 | Socket ownership fixes; starts and tabs run as the user end to end |

Answers to the questions about the spawn worker:

- **Is it forked as the user?** No. It keeps the daemon's account and changes user per child, so it needs a root daemon to serve anyone else.
- **Is it still started?** Yes, on unsupervised hosts and in Tddy Desktop (`tddy-daemon/src/main.rs:66`, `tddy-desktop/src-tauri/src/lib.rs:110`).
- **On supervised hosts?** No. `spawn_worker_for` returns `None` there (`tddy-spawn/src/supervisor_client.rs:86`), so nothing can fall back to running a session as the daemon.

What I searched: `git log --all` for deleted `Cargo.toml`, `main.rs` and `src/bin` files; `git log --all -S` for about 15 likely names; branch names; PR titles; `docs/`. The deleted-crate list shows only the early `tddy-permission` and `tddy-livekit-codegen`, plus session WIP snapshots that delete crates still on master. A design that was only discussed, or lived in a branch deleted before being fetched here, would not show up.

---

## Part 3. Proposed design

### The service

One long-running process per mapped OS user: **`tddy-userd`** (working name), running as that user.

```
systemd ─ tddy-supervisor [root]
            ├─ tddy-daemon        [tddy]    network, vault, registry, sessions list
            │     └── typed RPC ──► /run/tddy-userd/<user>.sock
            ├─ tddy-userd         [mantas]  git, files, tools, LSP, ssh
            ├─ tddy-userd         [alice]
            └─ session processes and PTYs [mantas]   unchanged
```

**Who starts it: the supervisor.** It already watches `users.yaml`, restarts services with backoff, and hands over listeners. It would start one instance per mapped user from a single declared template in `supervisor.yaml`.

**How the daemon talks to it.** The existing `tddy-rpc` framing over a unix socket (`tddy-stdio`), as used with the supervisor.

- The supervisor creates the socket in a root-owned directory, owned by `tddy`, mode `0600`, and hands the listener to `tddy-userd`. It cannot live in `/run/tddy-users/<user>/`, which the daemon may not enter.
- `tddy-userd` accepts only the daemon's uid (`SO_PEERCRED`).
- A version check on connect. A mismatch is an error, and the supervisor restarts both together.

**In the code.** A library crate defines a `UserOps` port with the operations as typed calls that take an OS user. Two adapters are chosen once at startup, as `SpawnBackendChoice` is:

- same user as the daemon (Desktop, `--user` install): call the library directly;
- supervised, different user: call `tddy-userd`.

If `tddy-userd` cannot be reached, the operation fails. It never runs in the daemon instead.

### What moves, and what does not

| Moves into `tddy-userd` | Why |
|---|---|
| All git on a user's repository (1a) | The largest broken group; often several commands per action |
| `ExecuteTool` file, shell and search tools; conversation worktrees | Security, and call volume |
| Language servers, index daemon, semantic index | Long-lived children that belong to the user |
| Outbound ssh to targets; `gh`; ssh-agent add; key reads; probes | Need the user's home and agent |
| x11vnc | Needs the user's display |

| Stays | Why |
|---|---|
| Vault, OAuth, LiveKit keys, Telegram, project registry | Daemon secrets and data. A user's process must not hold them |
| Session spawns and PTYs (supervisor) | They work, and must survive a `tddy-userd` restart. The supervisor also owns cgroup limits |
| Sandbox jails | Finish the wiring to the supervisor's `SpawnSandbox` instead |
| Signals to sessions | Use the supervisor's `SignalSession`, which exists |
| Clones | `tddy-git-clone` works. Fold it in later, if at all |

### Where I would challenge the idea

1. **"Everything" is too much.** See the table above. Moving PTYs would tie every open terminal to one more process that can crash.
2. **It does not protect users from a compromised daemon.** The daemon can already run `/bin/sh` as any mapped user through `exec_roots`, and `tddy-userd` must run shell commands too. What it does protect is the *daemon* from *agents*, by getting user code out of the `tddy` account.
3. **Brokered shells could fix most of this sooner.** The needed pieces exist: `tddy-tool-engine`'s `RemoteShell::over(port)` runs the tools over any `RemoteShell`, `OsUserShell` is one, and `target_worktrees.rs` already does remove, clean and restore over a shell. The costs are a supervisor spawn and two sockets per command, quoting everything into `sh -c`, no typed errors, and no home for language servers. I would use it for the urgent fixes and not as the end state.
4. **It does not solve the session directory.** The daemon and the user's processes both need to write there (1c). That needs its own decision, below.
5. **It adds operating cost.** One idle process per user, plus a new restart and upgrade path. Start it on first use, not at boot.

### Session directory: decision needed

- **(a) Split it (my recommendation).** The daemon keeps its record. What the user's processes write (coder session files, logs, token file, agent clones) goes in a user-owned directory created by the supervisor, such as `/var/lib/tddy-users/<user>/sessions/<id>/`. This also settles the open agent-clone question.
- **(b) Move whole sessions to `~/.tddy` of the user.** This is the original 2026-03 layout, but the daemon would then need `tddy-userd` for every session listing.
- **(c) Shared group permissions.** Smallest change, but every mapped user could reach the others' sessions unless there is one group per user.

### safe.directory

Adding `safe.directory` for `tddy` is tempting because it clears the visible error. Against it:

- Writes still fail, since `tddy` cannot write to the repository.
- Git then trusts that repository's config. Settings such as `core.fsmonitor` name programs to run, so whoever can edit the repo can run code as `tddy`. This is what the check prevents.
- It hides the remaining broken paths instead of moving them.

If start options are needed on radxa before a fix lands, limit it to the one repository, not `/mnt/data/Code/*`, and remove it afterwards.

---

## Part 4. PR breakdown

Two groups. The first is useful even if the second is never built.

**A. Fixes with what exists**

| # | PR | Size |
|---|---|---|
| A1 | Unsandboxed workspace tools run as the session's user through `OsUserShell`, or are refused. No in-daemon execution for another user | M |
| A2 | `ListProjectBranches`, default-remote detection and start base checks through the user's shell | S |
| A3 | Close, delete and cancelled-start worktree removal as the user; stop logging a removal that failed | M |
| A4 | Signals through the supervisor; treat `EPERM` as alive | S |
| A5 | Extend the spawn guard test to `tddy-worktree-service`, `tddy-work-queue`, `tddy-tool-engine`, `tddy-session-worktree`, `tddy-daemon-rpc`, with today's sites listed as known debt | S |

A1 has one seam: `route_tool` in `local_exec_tools.rs` is the single point every local tool call passes through, and it already picks a local or ssh shell there. It needs a check of what the shell-backed tools lack compared with the local ones (background jobs, LSP, semantic search).

**B. The per-user service**

| # | PR | Depends on | Size |
|---|---|---|---|
| B1 | `UserOps` port and local adapter; `ListProjectBranches` as the first caller | – | M |
| B2 | `tddy-userd` binary, RPC, peer check, version check; tested as the current user | B1 | M |
| B3 | Supervisor: per-user service template, socket hand-over, start on first use, `users.yaml` changes; `./install`, `./release` | B2 | L |
| B4 | Worktree service and inspector git | B3 | M |
| B5 | Work queue and PR-stack git, project-home git tools | B3 | L |
| B6 | `RemoteGitService` (drops `setpriv`) | B3 | S |
| B7 | `ExecuteTool` tools and conversation worktrees (replaces A1's shell route) | B3 | L |
| B8 | Language servers and index daemon | B7 | M |
| B9 | Outbound ssh, `gh`, ssh-agent add, `codex login`, x11vnc | B3 | M |
| B10 | Session directory split, agent clones | decision above | L |
| B11 | Sandbox jails through `SpawnSandbox` | – | L |
| B12 | Remove replaced `OsUserShell` callers; empty the A5 debt list | B4–B9 | M |

B4 to B9 can run in parallel after B3, though a registered `gh stack` would have to put them in a line.

**Missing test.** I found no test that runs a real supervisor, daemon and second OS user through close, tools or PR git. `os_user_shell_through_a_supervisor.rs` covers the shell only, and `vm_cgroups_acceptance.rs` covers an unprivileged daemon and cgroup limits. B3 should add one to `./vm-tests`, or this class of bug will keep being found on real hosts.

## Decisions for the operator

1. A1: run workspace tools as the user now through the shell, or refuse them until B7?
2. Session directory: (a), (b) or (c)?
3. Build group B after A, or stop at A and re-check?

My recommendation: A1 first, as a security fix, then A2 to A5, then B with option (a).
