# 2026-12-23 — A supervised session's agent-facing files live in the user's own home

**Date**: 2026-12-23
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate (`tddy-agent-launch`) plus one call site in `tddy-session-lifecycle`;
a new async port over an existing transport; the renewal loop turns async; no proto, no supervisor change
**Snapshot mode:** full
**Branch**: `fix/per-user/session-dir-in-user-home`

## Initial Discovery

Full codebase exploration that grounded this plan:
[initial-discovery.md](./2026-12-23-session-files-in-users-home-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Prerequisites

### ⚠ DURING — oversized files on the launch path

`packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn.md` (556 lines),
`packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md` (605) and
`packages/tddy-agent-launch/docs/code-issues/oversized-file-svc-signal-delete-session.md` (680) are
all on this change's path and none is claimed. Constraint: every new function lives in
`agent_session_home.rs`; each of those three files changes by a call-site line or two, net ≤ +5.

### ℹ ANSWERED — the session-directory decision the audit left open

The audit (`plans/per-user-service-audit.md` on `origin/docs/per-user/service-audit`, §3 "Session
directory: decision needed") asked (a) split, (b) whole session in `~/.tddy`, (c) group permissions.
The operator chose the user's own home; this change answers with **(a) split, into the user's home**
for the agent-facing files (see *Decisions*). Tool sessions are not answered here (see below).

### ⚠ DURING — [2026-11-28-orchestrator-dead-end-on-expired-token.md](../todo/2026-11-28-orchestrator-dead-end-on-expired-token.md)

The token file this change moves is the one #1249 introduced. Gap 1(c) (renewal resumes only for
tmux mains the startup re-attach finds) is unchanged; the re-attach call site gains the session's OS
user so it resumes from the right home.

### — Considered, not in this path

- [2026-12-09-os-user-shell-wiring-seams.md](../todo/2026-12-09-os-user-shell-wiring-seams.md) —
  the relay socket directory being a per-process temp dir. This change confirms that directory is
  daemon-private and must stay so (see *Relay directories* below); the entry stays open as written.
- [2026-12-21-supervised-agent-clone-and-cancel-worktree-as-user.md](../todo/2026-12-21-supervised-agent-clone-and-cancel-worktree-as-user.md)
  — agent clones under the session directory. Same family, different files; layout (b) there could
  reuse `UserSessionHome` once this lands. Not touched.
- `packages/tddy-spawn` has no `docs/code-issues/` — not analyzed; this change does not edit it.

## Affected Packages

- [`tddy-agent-launch`](../../../packages/tddy-agent-launch/README.md) — new `agent_session_home`
  module; pointer placement, token file and delete route through it.
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md) — the tmux
  re-attach passes the session's OS user to the token-renewal resume (one call site).
- [`tddy-tools`](../../../packages/tddy-tools/README.md) — docs only
  (`docs/session-resolution.md`: where a supervised session's pointer is).

## Related Feature Documentation

- [PRD-2026-12-23-session-files-in-users-home.md](../../ft/supervisor/1-WIP/PRD-2026-12-23-session-files-in-users-home.md)
- [tddy-supervisor](../../ft/supervisor/tddy-supervisor.md) — § *What still runs as the daemon user*

## Summary

On a supervised host the agent runs as the session's OS user, but its session pointer, its
`bin/tddy-tools` wrapper and its renewed agent token are written by the daemon, as the daemon, into
the daemon's own data directory (`/var/lib/tddy/.tddy/sessions/<id>/`, `nobody:nogroup`, files
`0600`). The agent cannot read them, so every `tddy-tools` route fails with *"the session pointer …
could not be read: Permission denied"*. This change puts those files in the user's own
`~/.tddy/sessions/<id>/`, created and written **as that user** through the supervisor-relayed shell
the launch already holds. The daemon's own session record stays where it is. Single-user hosts are
untouched.

## Background

Found by the radxa-cm5-io smoke test (per-user daemon deployed 2026-12-23): agent as `mantas`
(uid 1002); session state under `/var/lib/tddy/.tddy/sessions/<id>/` owned `nobody:nogroup`, mode
`0600` files; `/run/tddy-users/mantas/daemon.sock` (`mantas:mantas 0600`) and the worktree
(`mantas`) already correct.

## Scope

- [ ] `UserSessionHome` — owner-only writes, executable writes, reads and removal of
      `<user home>/.tddy/sessions/<id>/`, all through the user's shell
- [ ] `agent_session_home_for` — the user's home on a supervised cross-user host, the daemon's
      session directory otherwise; refused (no fallback) when the user has no home
- [ ] Session pointer + wrapper placed in the user's home as the user (`PointerHost::AsUser`)
- [ ] Agent token file written, renewed and resumed in the user's home as the user
- [ ] Delete and agent exit remove the user-home files as the user
- [ ] Start, resume and tmux re-attach resolve the agent session home once and use it
- [ ] Docs: `tddy-tools/docs/session-resolution.md`, `tddy-agent-launch/docs/agent-token-renewal.md`,
      supervisor feature doc
- [ ] Radxa-cm5-io smoke re-run: `tddy-tools send` from a `mantas` agent succeeds

## Technical Changes

### State A (Current)

| Artifact | Written by | Where | Mode | Agent (user) can |
|---|---|---|---|---|
| `session.json` pointer | daemon, `place_session_pointer_locally` | `<daemon data>/sessions/<id>/` | `0600` daemon | ❌ read |
| `bin/tddy-tools` wrapper | daemon, same | `<daemon data>/sessions/<id>/bin/` | `0755` daemon | ✅ exec, then fails on the pointer |
| `agent-session-token` | daemon, `write_session_token_file` + `RenewalLoop` | `<daemon data>/sessions/<id>/` | `0600` daemon | ❌ read (falls back to the env token, which expires at 24 h) |
| daemon record (`.session.yaml`, `changeset.yaml`, task logs) | daemon | `<daemon data>/sessions/<id>/` | daemon | not needed |
| `/tmp/tddy-relay-<pid>/` | daemon, `OsUserShell`/`coding_agent_relay` | `$TMPDIR` | `0700` daemon | not needed — the supervisor (root) connects |

The launch already holds the session user's shell (`session_user_shell(os_user)`: an `OsUserShell`
relayed by `tddy-supervisor` on a supervised host when the user is not the daemon's, else `None`)
and uses it for slot files and worktree hook prep — but not for the pointer or the token.

### State B (Target)

| Artifact | Single-user host (Desktop, `--user`, unsupervised) | Supervised host, session user ≠ daemon user |
|---|---|---|
| `session.json` pointer | unchanged: `<daemon data>/sessions/<id>/` via `Fs` | `~user/.tddy/sessions/<id>/session.json`, `0600`, written as the user |
| `bin/tddy-tools` wrapper | unchanged | `~user/.tddy/sessions/<id>/bin/tddy-tools`, `0755`, as the user; execs the daemon-resolved `tddy-tools` |
| `agent-session-token` | unchanged | `~user/.tddy/sessions/<id>/agent-session-token`, `0600`, written, renewed and read back as the user |
| session home directory | unchanged | `~user/.tddy/sessions/<id>/`, made by `umask 077; mkdir -p` as the user |
| daemon record | unchanged | unchanged (daemon's) |
| relay directories | unchanged | unchanged — daemon-private by design |

This is the same layout an ssh/coder target's session home already has
(`slot_files_over_shell::place_session_pointer_through`), so `tddy-tools` resolves a session the same
way on a target and on a per-user host.

### Delta (What's Changing)

#### `tddy-agent-launch`

- **New** `src/agent_session_home.rs`: `UserSessionHome { shell, dir }` (`new`, `dir`, `shell`,
  `write_owner_only`, `write_executable`, `read`, `remove_all`), `AgentSessionHome { Daemon(PathBuf),
  User(UserSessionHome) }`, `agent_session_home_for(os_user, session_id, daemon_session_dir) ->
  Result<AgentSessionHome, Status>`.
- `cli_session_pointer.rs`: `PointerHost::AsUser(UserSessionHome)`; `place_session_pointer`,
  `remove_placed_pointer`, `remove_session_pointer` handle it; `record_remote_owner_from` refuses it
  as it refuses `Local` (the daemon owns a pointer on this host).
- `agent_token_renewal.rs`: `begin_session_token_renewal` and `TokenRenewalSite::resume` take
  `&AgentSessionHome`; new `run_agent_token_renewal_step_in` (async, either home); `RenewalLoop`
  holds the home and checks asynchronously; `LaunchSessions::resume_session_token_file_renewal`
  takes the session's OS user.
- `session_hooks_worktree.rs`: `AsUser` preps through the home's shell (the same as today's
  `Local` + `as_user`).
- Call sites (start `opencode_cli_spawn.rs`, resume `opencode_cli_spawn/resume.rs` and
  `cli_agent_steps/resumed_wiring.rs`, `opencode_cli_spawn/start_steps.rs`, delete
  `svc_signal_delete_session.rs`): resolve the home once with `agent_session_home_for` and pass it.

#### `tddy-session-lifecycle`

- `svc_reattach_live_tmux_tabs.rs`: pass `os_user` to `resume_session_token_file_renewal`.

## Decisions & Trade-offs

**Chosen: split the session directory — the agent-facing files go to the user's own tddy home,
written as the user through the supervisor-relayed shell.**

| Option | For | Against | Verdict |
|---|---|---|---|
| **A. Agent-facing files in `~user/.tddy/sessions/<id>`, written as the user via `OsUserShell`** (chosen) | Files are the user's from birth — no `chown`, no new privileged supervisor op; reuses the shell the launch already holds and the target layout `tddy-tools` already knows; the daemon keeps reading its record directly | A supervisor relayed spawn per write (start ≈ 4, resume ≈ 4, a renewal ≈ once per 18 h); the daemon can no longer read the token file with `Fs` (it reads it through the shell on restart) | ✅ |
| B. Move the **whole** session directory into `~user/.tddy/sessions/<id>` (the direction read literally) | One location | The daemon (`nobody`) cannot read a `0700` home; ~40 call sites read `.session.yaml`/`changeset.yaml` directly, so every listing, liveness check and RPC would go through the supervisor — the audit's option (b) cost | ❌ |
| C. Daemon writes, then `chown`s (or a supervisor `Chown` RPC) | Small diff | `chown` is refused to an unprivileged daemon; a new privileged RPC widens the supervisor's surface; files still live in the daemon's tree, where the user cannot create anything | ❌ (operator: create as the user, not chown after) |
| D. Group-readable daemon directory (`0750`, shared group) | Smallest change | Every mapped user could read every other user's pointer and token unless there is one group per user | ❌ |
| E. Supervisor-created `/var/lib/tddy-users/<user>/sessions/<id>` (audit's (a)) | Independent of `$HOME` | New supervisor RPC and install changes; the operator prefers the user's home | ❌ |
| F. No files: everything in the agent's environment | No disk | The token must be renewed past 24 h while the agent runs (#1249); the pointer exists because env does not reach a tool server (`#session-isolation`) | ❌ |

**The home is the user's passwd home**, `<home>/.tddy/sessions/<id>`, not
`sessions_base_for_user(user, None)`: that function prefers `default_tddy_data_dir()`, which in a
debug build is the *daemon process's* checkout-relative `tmp/.tddy`, meaningless for another user.

**The wrapper execs the `tddy-tools` the daemon resolved for the agent** (`agent_tddy_tools`), not
whatever `command -v` finds on the user's shell `PATH` (the target path does that because the daemon
cannot know a target's binaries; on this host it can).

**Fail closed.** A supervised host whose session user has no resolvable home refuses the launch; the
files are never put back in the daemon's directory (CLAUDE.md: no fallbacks).

**Relay directories stay daemon-private.** `/tmp/tddy-relay-<pid>/` (and
`RelayEndpoint::socket_dir`) are where the *daemon* listens for the *supervisor* to connect; the
agent never connects there and nothing in its environment names them. Opening them to the session
user would let any session user reach the daemon's relay sockets. The smoke report's "the agent
can't enter its own relay directory" is correct behaviour, not a defect.

**Out of scope, recorded:**

- **Tool sessions** (`tddy-coder --daemon` via `SpawnSession`): the child writes its whole session
  record and logs into `--tddy-data-dir` (the daemon's), and `spawner.rs` `chown`s the agent def and
  provider route files. The daemon reads that record, so the fix is the daemon-reads-user-records
  design (option B's cost) — its own decision.
  → [2026-12-23-supervised-tool-session-writes-into-the-daemon-data-dir.md](../todo/2026-12-23-supervised-tool-session-writes-into-the-daemon-data-dir.md)
- **Headless conversations** are already refused for another OS user (`refuse_unless_daemon_user`).
- **Split / sandboxed agents** run as the daemon's account today (audit B11); their pointer stays local.

## Implementation Milestones (green steps)

1. **`UserSessionHome` file operations** over its `RemoteShell`: `write_owner_only` (`umask 077 &&
   mkdir -p '<dir>'`, then `write_file(…, OwnerOnly)`), `write_executable` (mkdir of the parent,
   `write_file`, `chmod 755 '<path>'`), `read` (`Ok(None)` for a missing file — distinguish a
   missing file from a failed read with `test -e` or an exit-status contract, never by swallowing
   errors), `remove_all` (`rm -rf '<dir>'`). Paths single-quoted with `tddy_core::ssh_exec::shell_single_quote`.
2. **`agent_session_home_for`**: `session_user_shell(os_user)` → `Some(shell)` ⇒
   `User(UserSessionHome::new(Arc::new(shell), home_dir_for_user(os_user)?, id))`, a missing home ⇒
   `Status::failed_precondition` naming the user; `None` ⇒ `Daemon(daemon_session_dir)`.
3. **Pointer as the user**: the `PointerHost::AsUser` arm of `place_session_pointer` writes
   `session.json` owner-only and `bin/tddy-tools` = `render_session_tools_wrapper(real_tddy_tools,
   <home>/session.json)` executable through the home, returning `PlacedSessionPointer { path:
   <home>/session.json, bin_dir: <home>/bin, host: AsUser }`; `remove_placed_pointer` runs
   `rm -f '<path>'` through the home's shell.
4. **Token file as the user**: `begin_session_token_renewal` (User) writes through the home and
   exports `TDDY_REMOTE_SESSION_TOKEN_FILE=<home>/agent-session-token`; `run_agent_token_renewal_step_in`
   holds the renewal decision of `run_agent_token_renewal_step` and writes through either home;
   `RenewalLoop` carries `fs` + `AgentSessionHome` and awaits the step (its "file gone → end"
   check reads through the home); `TokenRenewalSite::resume` reads through the home.
5. **Delete and exit**: `remove_session_pointer` (`AsUser`) and the delete path
   (`svc_signal_delete_session`) remove the user's session home with `remove_all` when the session
   ran as another user on this host (OS user from the session record).
6. **Wiring**: start (`opencode_cli_spawn.rs`), resume (`resume.rs`, `resumed_wiring.rs`) and
   `start_steps::place_slot_files_and_pointer` resolve `agent_session_home_for` once — the pointer host is
   `AsUser(home)` when the home is `User` and there is no target — and remove the two
   `TODO(session-files-in-users-home …)` markers; the tmux re-attach passes `os_user`.
7. **Docs** (changeset-wrapped): `tddy-tools/docs/session-resolution.md`,
   `tddy-agent-launch/docs/agent-token-renewal.md`, `docs/ft/supervisor/tddy-supervisor.md`.
8. **Gates**: `./test -p tddy-agent-launch`, `./test -p tddy-session-lifecycle` (scoped, 4 jobs),
   `./dev cargo clippy -p tddy-agent-launch -p tddy-session-lifecycle --all-targets -- -D warnings`;
   CI for the rest; then the radxa-cm5-io smoke re-run (operator).

## Testing Plan

**Level**: unit, in-process, against `InMemoryShell` (the user's shell as the supervisor relays it)
and `MemFs`/`DiskFs` (the daemon's filesystem) — the pattern of
`session_hooks_worktree/tests.rs::a_supervised_users_worktree_is_excluded_through_the_users_shell`.
A real supervisor + second OS user is out of reach of `./test` on this Mac; the end-to-end proof is
the radxa-cm5-io smoke re-run, and a `./vm-tests` scenario is the audit's B3 follow-up.

### Acceptance tests (all failing until green, except the single-user guards)

`packages/tddy-agent-launch/src/agent_session_home/agent_session_home_tests.rs`

- `a_users_session_home_is_in_their_own_tddy_home` — the path contract (passes: pure constructor)
- `an_owner_only_file_is_written_as_the_user_in_their_session_home` — step 1
- `the_session_home_directory_is_created_owner_only_by_the_user` — step 1
- `an_executable_is_written_as_the_user_and_made_runnable` — step 1
- `a_file_the_users_session_home_holds_is_read_as_the_user` — step 1
- `a_file_the_users_session_home_lacks_reads_as_none` — step 1
- `removing_a_users_session_home_removes_it_as_the_user` — step 1
- `a_session_running_as_this_daemons_own_user_keeps_its_agent_files_in_the_daemon_session_dir` —
  single-user guard, step 2

`packages/tddy-agent-launch/src/cli_session_pointer/cli_session_pointer_unit_tests.rs`

- `a_supervised_users_pointer_is_placed_owner_only_in_their_own_session_home` — step 3
- `a_supervised_users_wrapper_runs_the_daemons_tddy_tools_on_their_own_pointer` — step 3
- `a_supervised_users_pointer_is_removed_as_that_user_when_the_agent_exits` — step 3
- existing `a_placed_pointer_is_owner_only_with_its_wrapper_and_leaves_the_repo_untouched` —
  single-user guard (unchanged, passes)

`packages/tddy-agent-launch/src/agent_token_renewal/agent_token_renewal_tests.rs`

- `a_supervised_users_token_file_is_written_in_their_own_session_home_as_that_user` — step 4
- `a_due_token_in_a_users_session_home_is_renewed_there_as_that_user` — step 4
- `a_restart_resumes_renewal_from_the_token_file_in_a_users_session_home` — step 4
- existing renewal tests, now passing `AgentSessionHome::Daemon` — single-user guards (pass)

Steps 5 and 6 are wiring over the behaviour above; `/green` adds a delete-path test beside
`svc_signal_delete_session`'s existing ones if its seam allows it without a test-only `pub`.

## Technical Debt & Production Readiness

- `TODO(session-files-in-users-home green step 6)` at the two token-renewal call sites (red-phase
  surface: they pass `AgentSessionHome::Daemon`, today's behaviour).
- `#[allow(dead_code)]` on `PointerHost::AsUser` (constructed only by tests until step 6 wires it),
  marked `TODO(session-files-in-users-home green step 6)`.
- `todo!()` bodies in `UserSessionHome`, `agent_session_home_for`, `run_agent_token_renewal_step_in`
  and the `AsUser` arms — removed by green steps 1–5.

## Refactoring Needed

### From /validate-changes

### From /pr-wrap

## Validation Results

### /validate-changes

### /validate-tests

### /validate-prod-ready

### /analyze-clean-code
