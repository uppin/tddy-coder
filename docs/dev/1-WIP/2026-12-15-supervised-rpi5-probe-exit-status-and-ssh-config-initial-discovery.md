# Initial Discovery: Fresh Supervised Host (`rpi-5`) Remaining Failures (n94)

**Changeset**: [2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md](./2026-12-15-supervised-rpi5-probe-exit-status-and-ssh-config.md)
**Date**: 2026-12-15
**Passes**: 2

## Combined Conclusions

Audited `master` (`86baeb24d`) against work item `n94` ("A fresh supervised host (rpi-5) can list its hosts, serve an agent and start a session"). Note: `rpi-5.local` resolves (`10.4.67.122`) but is not in `known_hosts` on this host (`Host key verification failed`), so this audit is grounded in `master` (`86baeb24d`), the prior session `01a25fd5-6c5c-7423-96f0-c99e80822f12`, PRs #1177, #1202–#1208, and #1211 (`origin/investigate-rpi-5`).

### What already landed and works
- `#1177` (`optional-github-config`): headless daemon with `livekit:` and no `github:` joins the common room as an eligible peer and maps callers through `users.yaml`.
- `#1202`–`#1208` (`#supervised-host` 1/7–7/7): `/bin/sh` in `exec_roots`, same-user `OsUserShell` bypass, `openssh_agent`/`gcr/ssh` socket candidates, default `allowed_agents` in `daemon.yaml.production`, `owner_socket` fd-based adoption, `NewSessionModal` passphrase prompt, `BackendUserRunner` brokering as-user probes.
- `#1211` (`investigate-rpi-5`): `WellKnownAgentSockets` probes candidates over the agent wire protocol so a key-holding agent wins over an empty `gpg-agent` socket; `GitRemoteSshEnv` passes `SSH_AUTH_SOCK` into in-process `tddy-git` fetches/pushes.

### What STILL FAILS on `master` (`86baeb24d`)

#### A. Broken on EVERY supervised host (both `DAEMON_USER=tddy` != `os_user=mantas` AND `DAEMON_USER=mantas` == `os_user=mantas`)
1. **Brokered probe exit-status corruption & swallowed errors (`#1208` regression)** — `packages/tddy-host-service/src/host_tooling/subprocess.rs:226` and `packages/tddy-cli-sessions/src/tmux.rs:366` pass a plain exit code to `std::process::ExitStatus::from_raw(code)` without `<< 8` (unlike `packages/tddy-tool-engine/src/shell.rs:172`). On Unix, `from_raw(1)` decodes as signal 1 (`SIGHUP`) with `status.code() == None`. Also `subprocess.rs:118-127` swallows `runner.run_blocking(...)` `Err` into `-1`.
   - Breaks `GetHostTooling` (`git config` unset exits 1 → `"was killed by a signal"`; `gh auth status` logged out exits 1 → `"was killed by a signal"`), `GithubCli::ask` / `api_with_headers`, and `tmux` helpers.
2. **Dropped stderr across `BackendUserRunner` / `OsUserShell` / `SpawnRelayed`** — `UserRunOutput` (`packages/tddy-spawn/src/brokered_user_runner.rs:21-26`) has no `stderr` field (dropping stderr even on same-user `exec_forked`), and `tddy-supervisor`'s `SpawnRelayed` (`packages/tddy-supervisor/src/relay.rs:138`) logs stderr instead of relaying it.
   - Breaks `GetHostTooling` (`gh auth status` writes to stderr → empty output → always `ProbeOutcome::Failed`), `GithubCli::ask` (`refusal_for_exit` matches stderr for `NotLoggedIn`), `ListSshConfigHosts` / `ListDerivedHosts` (missing `~/.ssh/config` returns `Err("/usr/bin/cat exited with 1")`, which fails `config_read_is_absent`), `tmux` (`reports_no_session` / `listing_failure`), and `tddy-ssh-key` wrong-passphrase retry (`key_settle.rs:135-142`).
3. **`ListSshConfigHosts` / `ListDerivedHosts` fails when `~/.ssh/config` exists OR is absent** — `packages/tddy-host-service/src/ssh_config.rs:86-98`:
   - When absent: `cat exited with 1` (no stderr) does not match `config_read_is_absent` (`"no such file"` / `"not found"`), failing the listing.
   - When present (when daemon user != session user): line 96 calls `path.canonicalize()` in-process as `tddy`, failing with `Permission denied` on `0700` `~/.ssh`.

#### B. Broken on a default fresh supervised install (`sudo ./install --systemd`: `DAEMON_USER=tddy` != mapped `os_user=mantas`)
4. **Supervisor relay kills `ssh-add` on caller stdin EOF + no `PATH` in `OsUserShell::relayed_env`** —
   - `packages/tddy-ssh-key/src/key_settle.rs:112-126` writes the passphrase to `streamed.stdin`, calls `shutdown()`, and drops `stdin` so `tddy-askpass` gets EOF. `packages/tddy-supervisor/src/relay.rs:127-133` treats `from_caller` EOF (half-close `SHUT_WR`) as caller disconnect and immediately calls `on_caller_gone()` → `supervisor.stop_session(pid, grace)` (`SIGTERM`), killing `ssh-add` before it finishes loading the key.
   - `packages/tddy-spawn/src/os_user_shell.rs:152-168` sends only `HOME` (and optional `SSH_AUTH_SOCK`) to `SpawnKind::Relayed`, which uses `EnvironmentBase::Exactly` (`packages/tddy-supervisor/src/spawn_broker/child_environment.rs:59` — empty base, **no `PATH`**). So `tddy-tools list-models` (`CatalogRpcHandler::list_agent_models`) and relayed shell probes run with `PATH` unset (missing standard PATH and user `spawn_path_extra` / `~/.local/bin`).
5. **`WellKnownAgentSockets` & `WireProtocolAgentProbe` run in-process as `tddy`, failing on `0700` `/run/user/<uid>`** —
   - `packages/tddy-host-service/src/ssh_agent.rs:448-466, 542-571`: `DiskFs.metadata("/run/user/1000/...")` returns `PermissionDenied` for all 5 candidates, always returning the 1st candidate `/run/user/1000/ssh-agent.socket`.
   - Breaks `GetHostTooling` (`ssh_agent` always `Failed: Permission denied`) AND `ClonePlanner::settle_the_key` / `decide` / `SettlingGitKeyGate` (passes nonexistent `/run/user/1000/ssh-agent.socket` instead of `/run/user/1000/openssh_agent` to `OsUserShell` and `git clone` → `KeyRefusal::NoAgent`).
6. **Worktree setup & repo access run in-process as `tddy` on `mantas`'s cloned repo** —
   - `clone_repo_via_supervisor` clones into `/home/mantas/repos/<repo>` as `mantas`, then:
     - `service_util::project_repo_root` (`service_util.rs:69`) checks `repo_root.exists()` as `tddy` (fails on `0700` `/home/mantas`, default on Debian/RPi OS Bookworm).
     - `create_session_worktree` (`service_util.rs:226`) runs `git fetch` and `git worktree add` in-process as `tddy` (dubious ownership, cannot connect to `/run/user/1000` ssh-agent, cannot write into `mantas`'s `.git/worktrees` / `.worktrees`).
     - `spawner::create_child_log_config_and_streams` (`spawner.rs:320`) creates `<repo>/tmp/logs/child` in-process as `tddy`.
7. **Interactive CLI sessions (`claude-cli`, `cursor-cli`, `codex-cli`, `opencode-cli`) & tmux cannot start as another OS user under a supervised daemon** —
   - `packages/tddy-terminal-rpc/src/pty_runtime.rs:179` refuses with `CannotBecomeUser` before opening a PTY whenever `daemon_user != session_user`.
   - `packages/tddy-cli-sessions/src/tmux/pane_env.rs:159` calls `libc::chown` as `tddy` (`EPERM`).
   - `packages/tddy-agent-launch/src/host_coding_agents.rs:84-99` resolves agent binaries under `tddy`'s `$HOME/.local/bin` (`/var/lib/tddy/.local/bin`), not `mantas`'s.
   - Prior TODO records: `docs/dev/todo/2026-08-02-tddy-supervisor-follow-ups.md`, `2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md`, `2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md`, `2026-10-17-clone-passphrase-prompt-verification-gaps.md`, `2026-12-09-os-user-shell-wiring-seams.md`.

### Deferred-work / Code-issues cross-check (Step 2b)
- No open code-issue in any affected package carries `**Claimed by:**`. `packages/tddy-supervisor/docs/code-issues/oversized-file-server.md` is closed (392 lines); new PTY brokering helpers will live in a dedicated submodule `packages/tddy-supervisor/src/pty_broker.rs` to keep `server.rs` well under the 500-line budget.
- Relevant `docs/dev/todo/` entries:
  - `2026-09-06-loading-a-key-needs-a-privileged-socket-path.md` (read side answered by `n3`; `AddHostKey` write side still open → `⚠ DURING` in `n3`)
  - `2026-10-17-clone-passphrase-prompt-verification-gaps.md` (missing stderr on supervised `SpawnRelayed` breaks `ssh-add` failure/retry → `⚠ DURING` in `n1`, remote LiveKit verification gaps stay open)
  - `2026-12-09-os-user-shell-wiring-seams.md` (`OsUserShell` temp relay dir & `interactive()` stand-in → `⚠ DURING` in `n1` / `n5`)
  - `2026-08-02-tddy-supervisor-follow-ups.md` & `2026-08-03-tddy-supervisor-deliberate-gaps-and-follow-ups.md` (PTY brokering via supervisor / `SCM_RIGHTS` → `⚠ DURING` in `n5`; other items stay open)
  - `2026-11-02-tmux-listing-and-tab-use-two-privilege-drops.md` (tmux tab vs listing drop → `⚠ DURING` in `n5`)
  - `2026-11-08-install-renders-configured-harness-exec-roots.md` (harness binaries in `exec_roots` → `⚠ DURING` in `n5`)
  - `2026-11-09-daemon-creates-no-cgroup-scope-for-supervised-spawns.md` (cgroup scopes — unrelated to this streak)
  - `2026-11-21-jails-run-as-the-daemons-uid.md` (sandbox jails uid — unrelated to this streak)

### Verified Streak Architecture (Operator-approved 2026-12-15: Option 2 + `stderr_socket`)
- **Single linear stack (`#supervised-rpi5`, 5 nodes, waves `1 · 2 · 2 · 3 · 3`)**:
  - `n1` (`feature/supervised-rpi5/relayed-shell-io`, base `master`, Wave 1, 4 dependents): optional `stderr_socket` on `SpawnRelayedRequest`, half-close-safe `relay::pump` (`SHUT_WR` delivers stdin EOF without killing child; full hangup still stops child), `OsUserShell` per-user `PATH` + relayed `stderr`, `UserRunOutput.stderr`.
  - `n2` (`feature/supervised-rpi5/probe-exit-status-and-ssh-config`, base `n1`, Wave 2, 1 dependent `n5`): fix `ExitStatus::from_raw(code << 8)` & propagate brokered `Err` in `host_tooling/subprocess.rs` and `tmux.rs`, forward `UserRunOutput.stderr` through `subprocess.rs`, `tmux.rs`, `github_cli.rs`, `host_private_key.rs`, and remove in-process `path.canonicalize()` in `ssh_config.rs`.
  - `n3` (`feature/supervised-rpi5/brokered-agent-probe`, base `n2`, Wave 2, 1 dependent `n4`): broker `WellKnownAgentSockets` and `WireProtocolAgentProbe` as `os_user` via `BackendUserRunner` / `OsUserShell` when supervised and `daemon_user != os_user`, plus daemon startup wiring (`set_user_runner` alongside `tmux::set_user_runner`).
  - `n4` (`feature/supervised-rpi5/as-user-worktree-ops`, base `n3`, Wave 3, 0 dependents): run repo existence check, `git fetch`, `git worktree add`, `git push`, and worktree base/branch inspection as `os_user` through `OsUserShell` (`tddy-git` shell-backed helpers + `service_util` + `cli_session_worktree`), and place child log configs under `<tddy_data_dir>/sessions/<session_id>/logs` rather than `<repo_path>/tmp/logs/child` when `os_user != daemon_user`.
  - `n5` (`feature/supervised-rpi5/supervised-pty-spawn`, base `n4`, Wave 3, 0 dependents): `SpawnPty` RPC + `SCM_RIGHTS` PTY master fd handover in `tddy-supervisor`, `AdoptedPtyMaster` + `PtyRuntime::adopt_with_exit_hook` in `tddy-pty`, `SupervisorPtyBroker` in `tddy-spawn`, `CliSessionManager` supervised PTY routing + as-user tmux `pane_env` file writing in `tddy-cli-sessions`, and per-user agent binary resolution in `tddy-agent-launch`.

## Exploration 1: Full Supervised-Host End-to-End Audit on `master` (`86baeb24d`) — 2026-12-15

**Agent**: parent Grep/Glob/Read + CLI inspection
**Scope**: All three pillars of `n94` (list hosts, serve an agent, start a session) across `install`, `supervisor.yaml.production`, `daemon.yaml.production`, `tddy-supervisor`, `tddy-spawn`, `tddy-host-service`, `tddy-ssh-key`, `tddy-daemon-rpc`, `tddy-daemon`, `tddy-session-split`, `tddy-session-worktree`, `tddy-agent-launch`, `tddy-cli-sessions`, `tddy-terminal-rpc`, `tddy-pty`.

### Sequence
1. Checked disk (`df -h .`: 98G avail) and git HEAD (`86baeb24d`, branch `plan/rpi5-supervised-host`).
2. Read work item `n94` via `tddy-tools call-tool work_queue_status` (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`, host `LT-R1VXTH2V6H`).
3. Inspected earlier session `01a25fd5-6c5c-7423-96f0-c99e80822f12` metadata and reports, `origin/investigate-rpi-5` (PR #1211), `origin/feature/supervised-host/*` (PRs #1202–#1208), `docs/dev/changesets/2026-12-10-worktree-fetch-settled-agent.md`, `2026-12-06-optional-github-config.md`, and `2026-12-10-supervised-host-*.md`.
4. Tested read-only reachability of `rpi-5` / `rpi-5.local` (`10.4.67.122`): `Host key verification failed` (untrusted host key, not bypassed).
5. Read `supervisor.yaml.production`, `daemon.yaml.production`, `install` (lines 1465–1760), and related `docs/dev/todo/` entries.
6. Read `packages/tddy-host-service/src/{ssh_agent.rs,ssh_config.rs,derived_hosts.rs,host_private_key.rs,github_cli.rs,host_tooling.rs,host_tooling/subprocess.rs,host_tooling/readings.rs,service/listings.rs,service/derived_hosts.rs,service/host_keys.rs,service/host_roster.rs,ssh_agent_add.rs}`.
7. Read `packages/tddy-spawn/src/{brokered_user_runner.rs,os_user_shell.rs,supervisor_spawn.rs,spawner.rs}` and `packages/tddy-supervisor/src/{policy.rs,relay.rs,spawn_broker/spawn_plan.rs,spawn_broker/child_environment.rs,spawn_broker/fork_broker.rs}`.
8. Read `packages/tddy-ssh-key/src/{lib.rs,settle.rs,key_settle.rs,target_git_key.rs,login_run.rs}`.
9. Read `packages/tddy-daemon-rpc/src/{catalog.rs,catalog/ports.rs,catalog/agent_rows.rs,catalog/agent_models.rs,git_key_gate.rs}` and `packages/tddy-daemon/src/{runtime.rs,runtime/env.rs,runtime/mount_host.rs,runtime/mount_host/git_key_gate.rs,host_roster_wiring.rs}`.
10. Read `packages/tddy-agent-launch/src/{svc_start_session_core.rs,svc_ensure_project_available_for_start.rs,clone_planner.rs,clone_backend.rs,clone_ssh_env.rs,cli_session_worktree.rs,opencode_cli_spawn.rs,opencode_cli_spawn/harness_launch.rs,tool_session_spawn.rs,cli_agent_steps.rs,cli_harness_tmux.rs,host_coding_agents.rs}`.
11. Read `packages/tddy-cli-sessions/src/{tmux.rs,tmux/session.rs,tmux/pane_env.rs,cli_session_manager.rs,cli_session_manager/pty_spawn.rs,cli_session_manager/terminals.rs,cli_session_manager/tmux_terminal.rs}` and `packages/tddy-terminal-rpc/src/pty_runtime.rs`, `packages/tddy-pty/src/runtime.rs`, `packages/tddy-daemon-kernel/src/{user_paths.rs,privilege_drop.rs,spawn_as_user.rs}`, `packages/tddy-session-split/src/service_util.rs`, `packages/tddy-session-worktree/src/worktree.rs`.
12. Scanned `packages/*/docs/code-issues/` across all 10 candidate packages for claims (`Claimed by`).

### Grep / glob
| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `ExitStatus::from_raw` | `packages/` | `host_tooling/subprocess.rs:226` (bug), `tmux.rs:366` (bug), `tddy-tool-engine/src/shell.rs:172` (correct `<< 8`) |
| Grep | `setpriv\|portable_pty\|run_output_as_user` | `packages/` | `tddy-terminal-rpc/src/pty_runtime.rs`, `tddy-daemon-kernel/src/privilege_drop.rs`, `tddy-cli-sessions/src/tmux.rs` |
| Grep | `canonicalize` | `tddy-host-service`, `tddy-agent-launch`, `tddy-session-split` | `tddy-host-service/src/ssh_config.rs:96` (in-process `canonicalize()` on user `~/.ssh/config`) |
| Grep | `Claimed by` | `packages/*/docs/code-issues/` | 0 claimed issues in touched packages |

### Inspected files

#### `packages/tddy-host-service/src/host_tooling/subprocess.rs` (lines 105–133, 214–234)
**Why**: Verify how `#1208`'s brokered runner feeds `ProbeOutput`.
**Excerpt**:
```rust
        let (stdout, status) = match runner.run_blocking(&os_user, &program, &args) {
            Ok(output) => (output.stdout, output.status),
            Err(_) => (Vec::new(), -1),
        };
...
                let code = self
                    .brokered_status
                    .as_ref()
                    .and_then(|status| status.recv().ok())
                    .unwrap_or(-1);
                std::process::ExitStatus::from_raw(code)
```

#### `packages/tddy-cli-sessions/src/tmux.rs` (lines 357–370)
**Why**: Verify how `#1208`'s brokered runner feeds `run_tmux_as_user`.
**Excerpt**:
```rust
    if let Some(runner) = brokered_runner() {
        use std::os::unix::process::ExitStatusExt as _;
        let output = runner
            .run_blocking(os_user, &binary, args)
            .map_err(|e| TmuxError::new(format!("cannot run tmux as {os_user}: {e}")))?;
        return Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(output.status),
            stdout: output.stdout,
            stderr: Vec::new(),
        });
    }
```

#### `packages/tddy-host-service/src/ssh_config.rs` (lines 86–100, 162–165)
**Why**: Verify `ListSshConfigHosts` and `ListDerivedHosts` behavior under `SpawnedHostUserFiles` + supervisor.
**Excerpt**:
```rust
    let bytes = match files.read_as_user(os_user, path) {
        Ok(bytes) => bytes,
        Err(reason) => {
            if optional_if_missing && config_read_is_absent(&reason) {
                return Ok(Vec::new());
            }
            return Err(SshConfigHostsError::Unreadable(reason));
        }
    };
    let canonical = path
        .canonicalize()
        .map_err(|e| SshConfigHostsError::Unreadable(e.to_string()))?;
```

#### `packages/tddy-supervisor/src/relay.rs` (lines 127–139) & `packages/tddy-ssh-key/src/key_settle.rs` (lines 112–142)
**Why**: Verify passphrase loading over `OsUserShell::streamed_relayed`.
**Excerpt**:
```rust
// relay.rs:127-138
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut from_caller, &mut stdin).await;
        drop(stdin);
        on_caller_gone();
    });
...
    tokio::spawn(log_stderr(pid, stderr));

// key_settle.rs:112-127
    write_the_passphrase(&mut streamed, passphrase).await?; // calls shutdown()
    drop(stdin);
    let (_, stderr, exit) = tokio::join!(read_to_end(stdout), read_to_end(stderr), exit.wait());
```

#### `packages/tddy-spawn/src/os_user_shell.rs` (lines 152–168) & `packages/tddy-supervisor/src/spawn_broker/child_environment.rs` (lines 56–60)
**Why**: Verify `PATH` under `SpawnRelayed`.
**Excerpt**:
```rust
// os_user_shell.rs:152-168
    fn relayed_env(&self) -> Result<BTreeMap<String, String>, RemoteShellError> {
        let mut env = BTreeMap::new();
        if let Some(socket) = &self.agent_socket {
            env.insert("SSH_AUTH_SOCK".to_string(), socket.display().to_string());
        }
        let home = resolve_target_account(&self.os_user)?.home;
        env.insert("HOME".to_string(), home);
        Ok(env)
    }

// child_environment.rs:59
EnvironmentBase::Exactly => BTreeMap::new(),
```

#### `packages/tddy-host-service/src/ssh_agent.rs` (lines 448–466, 542–571)
**Why**: Verify how `WellKnownAgentSockets` behaves when daemon user != session user (`0700` `/run/user/<uid>`).
**Excerpt**:
```rust
        for candidate in candidates {
            match fs.metadata(&candidate) {
                Ok(meta) if meta.kind == tddy_fs::FsKind::Socket => found.push(candidate),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    unreadable.get_or_insert(candidate);
                }
                Err(_) => {}
            }
        }
```

#### `packages/tddy-session-split/src/service_util.rs` (lines 65–75, 226–250), `packages/tddy-terminal-rpc/src/pty_runtime.rs` (lines 179–192), `packages/tddy-cli-sessions/src/tmux/pane_env.rs` (lines 141–171)
**Why**: Verify cross-UID session start (`project_repo_root`, `create_session_worktree`, `PtyRuntime`, `tmux/pane_env`).
**Excerpt**:
- `service_util.rs:69`: `if !repo_root.exists()` (in-process as `tddy`).
- `service_util.rs:241`: `tddy_core::setup_worktree_for_session_with_optional_chain_base_and_ssh_env(...)` (in-process `git` as `tddy`).
- `pty_runtime.rs:179`: `plan_privilege_change_from(target, current)` returns `Err(CannotBecomeUser)` when `daemon_user != session_user`.
- `pane_env.rs:159`: `libc::chown(c_path.as_ptr(), uid, gid)` returns `EPERM` when `daemon_user != session_user`.

### Findings
All seven defects listed in Combined Conclusions are present on `master` (`86baeb24d`) and verified directly in production code.

## Exploration 2: Deep-Dive Surface & Crate Dependency Verification — 2026-12-15

**Agent**: parent Grep/Read
**Scope**: Protobuf/RPC/fork-broker wiring in `tddy-supervisor`; PTY master/reader/writer lifecycle in `tddy-pty`, `tddy-terminal-rpc`, and `tddy-cli-sessions`; git remote-shell & worktree wiring in `tddy-git`, `tddy-session-worktree`, `tddy-session-split`, `tddy-agent-launch`, `tddy-spawn`; `HostCodingAgents` & `DaemonToolHost` resolution; crate `Cargo.toml` dependency DAGs.

### Key Findings
1. **`tddy-supervisor` (`proto/supervisor.proto`, `protocol.rs`, `server.rs`, `server/rpc.rs`, `relay.rs`, `spawn_broker/fork_broker.rs`)**:
   - `SpawnRelayedRequest` cleanly accepts `optional string stderr_socket = 8;`. When present, `server::spawn_relayed` validates it with `connect_to_callers_socket` (`lstat` + `SO_PEERCRED`) before forking; when absent, stderr continues to be logged as today (zero impact on ACP stdio callers).
   - `relay::pump` currently fires `on_caller_gone()` as soon as `from_caller` hits EOF (`SHUT_WR`). Existing unit test `a_caller_that_hangs_up_is_reported_so_the_child_can_be_stopped` (`relay.rs:309`) pins full hangup (`drop(caller)`). Distinguishing `SHUT_WR` (close child stdin, keep pumping stdout/stderr) from full peer disconnect (`POLLHUP` / write-half closed) satisfies both contracts.
   - `server.rs` is 385 production lines (under the 500-line budget; `oversized-file-server.md` is closed). Placing new `SpawnPty` / `SCM_RIGHTS` logic in `packages/tddy-supervisor/src/pty_broker.rs` keeps `server.rs` well under budget.
   - `ForkBroker` owns the dedicated fork thread (`StdioMode::Plan | Piped`); extending it with a PTY mode (`openpty` + `TIOCSWINSZ` + `fchown` slave to target `uid:gid`, `TIOCSCTTY` + `dup2` in child `pre_exec`, returning `master: OwnedFd` in parent) fits cleanly into `PreExecSteps`.
2. **`tddy-pty` & `tddy-cli-sessions`**:
   - `tddy-pty` has no dependency on `tddy-supervisor` or `tddy-spawn` and should stay transport-agnostic: an `AdoptedPtyMaster` (wrapping `OwnedFd` implementing `portable_pty::MasterPty`) and `PtyRuntime::adopt_with_exit_hook` reuse `spawn_reader_with_master`, `spawn_pty_writer`, `wait_for_reader_drain`, `PtyRegistry`, and `TaskChannel` identically.
   - `tddy-cli-sessions` ALREADY depends on `tddy-spawn`, `tddy-pty`, and `tddy-terminal-rpc` (unlike `tddy-terminal-rpc`, which is shared with `tddy-tools` and has no `tddy-spawn` dep). Routing supervised cross-user PTY spawns in `CliSessionManager::spawn_tool_on` through `tddy-spawn`'s `SupervisorPtyBroker` avoids adding any new crate dependency!
   - `tddy-cli-sessions/src/tmux.rs:34` already establishes the `OnceLock<BackendUserRunner>` process-global backend wiring pattern (`set_user_runner`), called once at daemon startup (`svc_terminal_ports.rs:174`).
3. **`tddy-host-service` (`ssh_agent.rs`, `ssh_config.rs`, `host_private_key.rs`, `host_tooling/subprocess.rs`, `github_cli.rs`)**:
   - `WellKnownAgentSockets` has 8 call sites across 6 crates. Providing both `set_user_runner(BackendUserRunner)` (wired once at daemon startup alongside `tmux::set_user_runner`) and a testable `WellKnownAgentSockets::with_user_runner` / `BrokeredAgentSockets` fixes all 8 production call sites while keeping unit/acceptance tests isolated from global state.
   - `tddy-host-service` already depends on `tddy-spawn`.
4. **`tddy-git` & `tddy-session-split` & `tddy-spawn`**:
   - `tddy-git` ALREADY depends on `tddy-remote-shell` (`packages/tddy-git/src/remote_checkout.rs`). Adding shell-backed local-repo worktree helpers (`as_user_worktree.rs` operating on an existing `repo_root` through `&dyn RemoteShell`) lets `tddy-session-split::service_util` and `tddy-agent-launch::cli_session_worktree` run repo existence checks, `git fetch`, `git worktree add`, `git push`, and worktree inspection as `os_user` through `OsUserShell` when supervised and `daemon_user != os_user`.
   - `packages/tddy-spawn/src/spawner.rs:914` (`create_child_log_config_and_streams`) currently creates `<repo_path>/tmp/logs/child` in-process as `tddy`. Placing child log config under `<tddy_data_dir>/sessions/<session_id>/logs` when `os_user != daemon_user` removes the daemon's need to write into `os_user`'s repository.
5. **`tddy-agent-launch` (`host_coding_agents.rs`, `spec_launch.rs`)**:
   - `HostCodingAgents::resolve` currently resolves binaries only through `DaemonToolHost` (in-process `stat` + daemon's `$HOME/.local/bin`). Adding `resolve_for_user(&self, id, binary_override, os_user, user_shell)` resolves deps (`tddy-tools`) on the daemon host and resolves the agent binary in `os_user`'s environment (`$HOME/.local/bin` + `spawn_path_extra` + `PATH`) via `OsUserShell` (`command -v`) when `os_user != daemon_user` on a supervised host.
6. **Verified Dependency Edges & Linear Stack (`#supervised-rpi5`, waves `1 · 2 · 2 · 3 · 3`)**:
   - `n1` (`relayed-shell-io`, Wave 1) → `n2` (`probe-exit-status-and-ssh-config`, Wave 2: consumes `UserRunOutput.stderr`)
   - `n1` → `n3` (`brokered-agent-probe`, Wave 2: consumes `OsUserShell`/`BackendUserRunner` `PATH` + `UserRunOutput.stderr`)
   - `n1`, `n3` → `n4` (`as-user-worktree-ops`, Wave 3: consumes `OsUserShell` `PATH` + `stderr` and `WellKnownAgentSockets` for SSH fetches)
   - `n1`, `n2` → `n5` (`supervised-pty-spawn`, Wave 3: consumes `OsUserShell` stdin half-close + `PATH` + `stderr`, `tmux.rs` exit-status/stderr fix, and shares `tddy-supervisor` proto/server with `n1`)
