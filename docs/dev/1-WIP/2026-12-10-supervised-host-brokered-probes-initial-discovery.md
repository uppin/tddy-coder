# Initial Discovery: Supervised-host start fixes (whole work)

**Changeset**: per-node companions copied from this file as Exploration 1
**Date**: 2026-12-10
**Passes**: 1

## Combined Conclusions

A freshly installed supervised host (`sudo ./install --systemd`, daemon as the `tddy` system user under root `tddy-supervisor`) cannot yet list its hosts, serve an agent or start a session. Seven verified defects, one node each:

1. **Modal passphrase (web)** — `CreateSessionPane.tsx:341-345` mounts `StartPassphrasePrompt` (slot in `tddy-session-create-web`, filled by `tddy-web`'s `HostStartPassphrasePrompt` → `useHostPromptAnswer` → `HostPassphraseDialog`); `NewSessionModal.tsx` (497 lines) never mounts it and `useNewSessionModalStart.ts` exposes only `start/starting/error`, so a modal start whose clone needs a passphrase stalls 120 s invisibly. The dialog/prompt-id path already exists (#1188: `PendingPassphraseItem` binds `useHostPromptAnswer(daemonInstanceId, …, promptId)`; Desktop notifications ride the same prompt) — the fix mounts the existing slot, never a second dialog.
2. **Agent sockets (host-service)** — `ssh_agent.rs:478-487` `runtime_dir_agent_socket_on` tries `ssh-agent.socket`, `gnupg/S.gpg-agent.ssh`, `keyring/ssh`; the target probe in `tddy-ssh-key/src/target_git_key.rs:200-201` also tries `gcr/ssh` and `openssh_agent`. The daemon-host list misses the last two.
3. **Same-user shell (spawn)** — `OsUserShell` (`os_user_shell.rs:399-420`) dispatches on `SpawnBackendChoice` only: under a supervisor every command relays, even when `os_user` is the daemon's own user, yielding `tddy-supervisor at /run/tddy-supervisor.sock: Permission denied (os error 13)`. `spawner.rs:1188` already computes `same_user` via `plan_privilege_change` (`privilege_drop.rs:319-324`: `PrivilegeChange::None` when uid/gid match) — the shell does not.
4. **exec_roots /bin/sh (install)** — `supervisor.yaml.production` renders bin dir + resolved git/ssh-add/ssh-keygen only; `OsUserShell::SH = /bin/sh` (dash on Debian/Raspberry Pi OS) is refused by the supervisor. `install` keeps an existing `supervisor.yaml` verbatim (only `migrate_spawn_policy_keys` rewrites old keys), so reinstalling never repairs it.
5. **No default agent (install)** — `daemon.yaml.production` ends at `allowed_tools`; no `allowed_agents`, so `DaemonConfig::allowed_agents` is empty and a fresh host serves no agent. `dev.daemon.yaml:163` lists seven for comparison. An existing `daemon.yaml` is likewise preserved.
6. **Per-user daemon socket (daemon-kernel)** — handed-over sockets are adopted via `owner_socket::vet_on` (`owner_socket.rs:408-449`), which stats the socket **path** (lines 421-424); the daemon (unprivileged `tddy`) cannot stat a path inside another user's `0700` directory, so adoption fails and the socket is never served (`agent_tool_sockets/bind.rs:59-75`, serving is lazy in `ensure_bound_blocking_on`).
7. **Unbrokered as-user spawns (host-service/cli-sessions/daemon)** — `spawn_as_user::{run_capture_as_user,run_output_as_user,start_output_as_user}` fork+setuid directly, which a non-root daemon cannot do for another user (`CannotBecomeUser`). Call sites: `host-service/src/service/builders.rs:75,85` (wiring `SpawnedHostUserFiles`, `SubprocessHostToolingProbe`), `host_private_key.rs`, `host_tooling/subprocess.rs`, `github_cli.rs`, `tddy-daemon/src/host_roster_wiring.rs:118`, `tddy-cli-sessions/src/tmux.rs:167,582`, `tddy-daemon-rpc/src/catalog/ports.rs:124`. The brokered capture path already exists: `OsUserShell`'s relayed spawn (stdout + exit, stderr logged by the supervisor). Recorded since 2026-09-06 in `docs/dev/todo/2026-09-06-unprivileged-daemon-cannot-probe-another-os-user.md` ("the supervisor brokers the spawn" — now decided).

Step 2b: `docs/dev/todo/2026-09-06-…` is resolved by n7; `2026-11-08-install-renders-configured-harness-exec-roots.md` stays open (operator-deferred, unrelated seam); `2026-12-09-os-user-shell-wiring-seams.md` stays open (relay-dir + PTY stand-in, not touched). No `Claimed by:` code issue sits in any node's files. Oversized files (>500 lines) among targets — `ssh_agent.rs` (803), `os_user_shell.rs` (554), `owner_socket.rs` (510), `tmux.rs` (949), `install` (1833): no splits in this streak; edits stay minimal.

## Exploration 1: Findings verification — 2026-12-10

**Agent**: parent Grep/Glob/Read
**Scope**: the seven findings, the #1188 prompt path, install templates, supervisor spawn kinds

### Sequence

1. Read `.agents/commands/plan-streak.md`, `pr-stack`/`planning`/`tdd`/`deferred-work` skills and references — the two-pass contract.
2. Grep `StartPassphrasePrompt`, Read `NewSessionModal.tsx`, `useNewSessionModalStart.ts`, `CreateSessionPane.tsx:320-360`, `StartPassphrasePrompt.tsx`, `HostStartPassphrasePrompt.tsx`, `useHostPromptAnswer.ts`, `PendingPassphraseItem.tsx`; Read `docs/ft/daemon/clone-ssh-passphrase.md`, `docs/ft/web/hosts-screen-add-key.md` — finding 1 and the reuse constraint.
3. Read `ssh_agent.rs:415-500`, `target_git_key.rs:180-230` — finding 2.
4. Read `clone_planner.rs:100-200`, `os_user_shell.rs` (full), `supervisor_client.rs`, `spawner.rs:1150-1330`, `privilege_drop.rs:280-340` — finding 3.
5. Read `supervisor.yaml.production`, `daemon.yaml.production`, `install` render/migration sections (`:799-990`, `:1500-1600`) — findings 4, 5.
6. Read `owner_socket.rs`, `agent_tool_sockets.rs`, `agent_tool_sockets/bind.rs`, `runtime/build_context.rs:355-380` — finding 6.
7. Grep `spawn_as_user` call sites; Read `spawn_as_user.rs`, `builders.rs:60-100`, `host_roster_wiring.rs:100-140`, `tmux.rs` excerpts, supervisor proto spawn kinds — finding 7.
8. Step 2b scan of `docs/dev/todo/` and `packages/*/docs/code-issues/` for the touched packages.

### Findings

Each finding reproduced at the lines above; no finding was stale. Pass 1's links are predictions; pass 2 revises any the real signatures disprove (plan-streak Step 6h).
