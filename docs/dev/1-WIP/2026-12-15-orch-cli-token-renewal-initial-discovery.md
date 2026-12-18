# Initial Discovery: Orchestrated Sessions Git SSH Wrapper

**Changeset**: [2026-12-15-orch-cli-token-renewal.md](./2026-12-15-orch-cli-token-renewal.md)
**Date**: 2026-12-15
**Passes**: 2

## Combined Conclusions

### Live reproduction (this orchestrated session `01a2783d-7608-7231-a060-e3df58c1a3af`)

This session was started by orchestrator `01a20f10-4a30-7df1-8c63-d12aec760d68` as a local CLI session (`antigravity-cli` on this daemon host). Its environment has:
- `GIT_SSH_COMMAND=tddy-tools git-ssh`
- `TDDY_REMOTE_DAEMON_SOCKET=/home/mantas/.tddy/run/mantas/daemon.sock`
- `TDDY_REMOTE_DAEMON_URL=http://127.0.0.1:9000`
- `TDDY_REMOTE_SESSION_ID=01a2783d-7608-7231-a060-e3df58c1a3af`
- `TDDY_REMOTE_SESSION_TOKEN=<set, 462 bytes>`
- `TDDY_SOCKET`: **unset** (unmanaged CLI session — no workflow toolcall socket)
- `SSH_AUTH_SOCK`: **unset**
- `.tddy/session.json`: present (carries the `notify` map with `TDDY_SESSION_ID`, `TDDY_OS_USER`, `TDDY_HOOK_TOKEN`, `TDDY_DAEMON_SOCKET`).

Running `git ls-remote git@github.com:uppin/tddy-coder.git HEAD` failed immediately (exit 128):
```
tddy: git-ssh: session 01a2783d-7608-7231-a060-e3df58c1a3af records no owner to ask about its SSH key
fatal: Could not read from remote repository.
```

### Root causes found (State A)

Note first on binary names: `tddy-remote-git-repo` is the LiveKit facilitator git transport (`<daemon-instance-id>:<project>`), whereas an agent's forge fetch/push over SSH uses `GIT_SSH_COMMAND="tddy-tools git-ssh"` (wired by `tddy_agent_launch::session_git::session_git_environment_of` → `agent_git_ssh_environment()`).

#### A. Four compounding defects break `tddy-tools git-ssh` for orchestrated (and all unmanaged local) CLI sessions

1. **Local sessions never record `owner_subject` (`tddy-agent-launch`):**
   - `opencode_cli_spawn.rs:455`: `owner_subject: target.as_ref().map(|_| subject.clone())` — writes `None` whenever `target.is_none()`.
   - `opencode_cli_spawn/resume.rs:74-82`: only backfills `owner_subject` when `metadata.target.is_some()`.
   - `cli_branch_starts.rs:415` (`start_spawned_cli_child`, used by `GrillMeConversationSpawnHandler::spawn_conversation`): passes `subject: String::new()` even though `child.account_access` knows the owner.
   - Result: `TargetSessionsSshKeys::settle` immediately refuses with `session <id> records no owner to ask about its SSH key`.

2. **`OwnSessionSshKeys` (`TargetSessionsSshKeys` in `packages/tddy-agent-launch/src/target_ssh_key.rs`) only handles target sessions, never local daemon-host sessions:**
   - `tddy-tools git-ssh` (`packages/tddy-tools/src/git_ssh.rs:163-186`) routes over `TDDY_SOCKET` only when `TDDY_SOCKET` is set (managed workflow sessions only). Every unmanaged local CLI session (including all orchestrated workers started via `StartSession`, `work_item_spawn_session`, `work_group_spawn_session`, `spawn_conversation`, or plain interactive sessions) has no `TDDY_SOCKET` and routes through `SettleOwnSshKey` on `ActivityServiceImpl`.
   - `TargetSessionsSshKeys::settle` unconditionally calls `self.launch.tab_target_shell().target_of(&session_dir, owner)` — which fails for any local session (`session <id> records no target`).
   - For local sessions (`metadata.target.is_none()`), `OwnSessionSshKeys::settle` must instead settle on this daemon host as `os_user` via `SessionSshKeyHandler` (`OsUserShell`, `WellKnownAgentSockets`, `self.launch.spawn_backend`, `self.launch.the_daemon_host_key_loading()`, `self.launch.askpass`).

3. **CLI agents without `Capability::OperatorNotify` (`codex-cli`, `opencode-cli`, `muse-cli`, `warp-cli`, `oz-cli`) get no `hook_token` / no `.tddy/session.json` own-session credentials, and `SettleOwnSshKey` refuses them:**
   - `cli_agent_steps.rs:146`: `has_hooks` is `spec.has(Hooks) || spec.has(OperatorNotify) || (on_target && reports_to.is_some())`, so `codex-cli`, `opencode-cli`, `warp-cli`, `oz-cli` mint no `hook_token` at all.
   - `cli_agent_steps.rs:183` & `resumed_wiring.rs:109`: `notify_env` (the five `TDDY_SESSION_ID`/`TDDY_OS_USER`/`TDDY_HOOK_TOKEN`/`TDDY_DAEMON_SOCKET`/`TDDY_DAEMON_URL` pairs placed in `.tddy/session.json`) is populated only when `spec.has(Capability::OperatorNotify)` and `role_name.is_empty()`. Without it, `tddy-tools git-ssh` fails with `TDDY_SESSION_ID` / `TDDY_HOOK_TOKEN is not set`.
   - `packages/tddy-session-activity/src/service/own_session_ssh_key.rs:48`: `settle_own_ssh_key_impl` gates on `self.session_offers(session_type, Capability::OperatorNotify)` — refusing `codex-cli`, `opencode-cli`, `muse-cli`, `warp-cli`, `oz-cli` even if they hold a valid `hook_token`.

4. **`tddy-tools git-ssh` does not pass the settled `SSH_AUTH_SOCK` to `exec ssh -o BatchMode=yes`:**
   - On a daemon host (especially supervised / systemd daemons, including this host right now), the spawned agent process has `SSH_AUTH_SOCK` unset.
   - `tddy_ssh_key::settle_key_for_ssh_host` returns `Ok(GitKey)` carrying the exact verified `agent` socket path (`GitKey::InAgent { agent, .. }` / `GitKey::AgentIdentity { agent }`), which `SessionSshKeyHandler` currently discards (`Ok(_) => SshKeyResponse::Ready`).
   - When `tddy-tools git-ssh` subsequently runs `exec_ssh(&args.args)` with `SSH_AUTH_SOCK` unset, `ssh -o BatchMode=yes` cannot reach the ssh-agent where the daemon just loaded the key and fails with `Permission denied (publickey)`.
   - Returning an optional `agent_socket` on `SshKeyResponse::Ready` / `SettleOwnSshKeyResponse` (populated for `KeySite::DaemonHost` settlements when `GitKey` names an agent socket) and setting `SSH_AUTH_SOCK` in `exec_ssh` when present lets `ssh` talk to the exact agent that was settled.

5. **Secondary observation — target `tddy-tools` bash shim (`#host-launch 4/5`, commit `3cb3d537b`):**
   - `packages/tddy-host-roster/src/shim_script.sh` is installed as `<worktree>/.tddy/bin/tddy-tools` prepended to `PATH` on target sessions and only handles `send` and `monitor`; any other subcommand (including `git-ssh`) exits with `tddy-tools: 'git-ssh' is not available on a target`.

#### B. Separate issue mentioned in prompt: `tddy-tools send` failing `UNAUTHENTICATED` after 24 h

- `packages/tddy-session-tool-client/src/session_token.rs` spawns `spawn_session_token_renewal()` **only** in `tddy-tools --mcp` (`packages/tddy-tools-cli/src/main.rs:335`), storing the renewed token in a process-local `static RENEWED_TOKEN: RwLock<Option<String>>`.
- Ordinary unmanaged CLI workers do not even run `tddy-tools --mcp`, and short-lived CLI commands (`tddy-tools send`, `monitor`, `call-tool`, `list-tools`) inherit only the original spawn-time `TDDY_REMOTE_SESSION_TOKEN` env var (24 h TTL), never renewed.
- Existing backlog entry `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md` records the related gap and an explicit operator rejection: *"Rejected: a refresh tool authenticated by the session's `hook_token`. It would turn a session-long secret into a credential that mints tokens."*

### Step 2b deferred-work scan

- **Claimed code issues** in touched packages (`tddy-agent-launch`, `tddy-tools`, `tddy-session-activity`, `tddy-service`, `tddy-session-lifecycle`, `tddy-session-tool-client`, `tddy-daemon-rpc`): **NONE**.
- **Unclaimed code issues on touched files:**
  - `packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md`: **541 production lines** (budget 500, unclaimed). If we touch `resume.rs`, keep any edit minimal or route through a helper in a smaller module (`opencode_cli_spawn/resume/session_record.rs` or similar).
  - `packages/tddy-agent-launch/docs/code-issues/complexity-cli-agent-steps-wire-session-agent.md` & `complexity-cli-agent-steps-resumed-wiring-resumed-session-wiring.md` & `complexity-opencode-cli-spawn-start-cli-harness-session.md` — keep edits extracted into small named helpers so complexity does not grow unnecessarily.
  - `packages/tddy-tools-cli` and `packages/tddy-core` have no `docs/code-issues/` directory (not yet analyzed).
- **Relevant `docs/dev/todo/` entries:**
  - `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md` — relevant if token expiry for `tddy-tools send` is in scope (records the rejected `hook_token`-mints-token option).
  - `docs/dev/todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md` — notes `tddy-toolcall/src/toolcall/listener.rs` (868 lines) and `opencode_cli_spawn/resume.rs`.

## Exploration 1: Live reproduction + git-ssh / owner / hook_token / token-renewal trace — 2026-12-15

**Agent**: parent Grep/Glob/Read + live shell reproduction
**Scope**: `tddy-agent-launch`, `tddy-session-activity`, `tddy-tools`, `tddy-toolcall`, `tddy-service`, `tddy-ssh-key`, `tddy-host-service`, `tddy-session-lifecycle`, `tddy-session-tool-client`, `tddy-coding-agent-specs`, `tddy-remote-git-repo`, `tddy-host-roster`, `docs/dev/changesets/`, `docs/dev/todo/`, `docs/ft/daemon/`.

### Sequence

1. Checked worktree disk space (`df -h .`: 98G avail / 56% used), branch (`plan/orchestrated-git-ssh-wrapper`), `work_queue_status` for `n116`.
2. Checked non-secret env var names in this orchestrated session (`GIT_SSH_COMMAND=tddy-tools git-ssh`, `SSH_AUTH_SOCK` unset, `TDDY_SOCKET` unset, `TDDY_REMOTE_*` set, `.tddy/session.json` present).
3. Ran `git ls-remote git@github.com:uppin/tddy-coder.git HEAD` → reproduced exit 128: `tddy: git-ssh: session 01a2783d-7608-7231-a060-e3df58c1a3af records no owner to ask about its SSH key`.
4. Read `docs/dev/changesets/2026-12-10-worktree-fetch-settled-agent.md`, `2026-12-10-key-unlock-{agent,daemon,target}-git-key.md`, `2026-11-28-agent-session-token-renewal.md`.
5. Grepped `records no owner to ask`, `TDDY_HOOK_TOKEN`, `GIT_SSH_COMMAND`, `tddy-remote-git-repo`, `TDDY_REMOTE_SESSION_TOKEN`, `owner_subject`, `SettleOwnSshKey`, `SSH_AUTH_SOCK`, `agent_socket`.
6. Read `packages/tddy-agent-launch/src/target_ssh_key.rs`, `session_ssh_key.rs`, `session_git.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/resume.rs`, `opencode_cli_spawn/session_start.rs`, `opencode_cli_spawn/start_steps.rs`, `cli_agent_steps.rs`, `cli_agent_steps/resumed_wiring.rs`, `cli_branch_starts.rs`, `cli_session_pointer.rs`, `notify_env.rs`, `conversation_spawn.rs`, `conversation_spawn_handler.rs`, `svc_start_session_core.rs`, `launch_ports.rs`, `tab_target_shell.rs`, `session_acting_identity.rs`, `shim_install.rs`.
7. Read `packages/tddy-session-activity/src/service/own_session_ssh_key.rs`, `tests/own_session_ssh_key_acceptance.rs`.
8. Read `packages/tddy-tools/src/git_ssh.rs`, `send_cli.rs`, `notify_cli.rs`, `session_source.rs`, `docs/session-resolution.md`.
9. Read `packages/tddy-toolcall/src/toolcall/ssh_key.rs`, `packages/tddy-service/proto/activity.proto`, `packages/tddy-ssh-key/src/key.rs`, `packages/tddy-host-service/src/ssh_agent.rs`, `packages/tddy-session-tool-client/src/lib.rs`, `session_token.rs`, `packages/tddy-remote-git-repo/src/lib.rs`, `packages/tddy-host-roster/src/shim_script.sh`.
10. Read `docs/ft/daemon/clone-ssh-passphrase.md`, `docs/ft/daemon/target-session-ssh-key.md`, `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md`, `docs/dev/todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md`, and scanned `packages/*/docs/code-issues/` for claimed/relevant records.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| rg | `records no owner to ask` | `packages/` | `packages/tddy-agent-launch/src/target_ssh_key.rs:115` |
| rg | `owner_subject` | `packages/` | `opencode_cli_spawn.rs:455`, `opencode_cli_spawn/resume.rs:76,81`, `target_ssh_key.rs:110` |
| rg | `SettleOwnSshKey\|own_session_ssh_keys` | `packages/` | `tddy-service/proto/activity.proto:96,659`, `tddy-session-activity/src/service/own_session_ssh_key.rs`, `tddy-agent-launch/src/target_ssh_key.rs:145`, `tddy-tools/src/git_ssh.rs:84` |
| rg | `session_type:\|capabilities:` | `packages/tddy-coding-agent-specs/specs/*.yaml` | `claude`, `cursor`, `antigravity` have `operator_notify`; `codex`, `opencode`, `muse`, `warp`, `oz` do not |
| rg | `SSH_AUTH_SOCK` | `packages/tddy-cli-sessions/`, `tddy-agent-launch/src/opencode_cli_spawn/` | Not set for local CLI spawns |
| rg | `Claimed by:` | `packages/*/docs/code-issues/` (touched pkgs) | None |

### Inspected files

#### `packages/tddy-agent-launch/src/opencode_cli_spawn.rs`
**Why**: Check how CLI session metadata records `owner_subject` and `hook_token`.
**Excerpt** (lines 448-456):
```rust
        hook_token: wiring.hooks.map(|hooks| hooks.hook_token),
        ...
        target: target.clone(),
        // Who reached the target, for a caller-less re-attach to resolve it again (D3).
        owner_subject: target.as_ref().map(|_| subject.clone()),
```

#### `packages/tddy-agent-launch/src/target_ssh_key.rs`
**Why**: Trace the exact failure reproduced in this orchestrated session.
**Excerpt** (lines 109-138):
```rust
        let Some(owner) = metadata
            .owner_subject
            .as_deref()
            .filter(|owner| !owner.is_empty())
        else {
            return refused(format!(
                "session {session_id} records no owner to ask about its SSH key"
            ));
        };
        let target = match self
            .launch
            .tab_target_shell()
            .target_of(&session_dir, owner)
        {
            Ok(target) => target,
            Err(status) => return refused(status.message().to_string()),
        };
```

#### `packages/tddy-agent-launch/src/cli_agent_steps.rs`
**Why**: Check which agents get `hook_token` and `notify_env` in `.tddy/session.json`.
**Excerpt** (lines 146-198, 296-298):
```rust
    let hooks = has_hooks(spec, on_target && reports_to.is_some())
        .then(|| claude_cli_hooks(config, agent_tool_socket, spec, tddy_tools_path));
...
    if let (true, Some(hooks)) = (spec.has(Capability::OperatorNotify), hooks.as_ref()) {
        system_prompt_file = crate::notify_env::agent_notify_unless_role(..., &mut notify_env)?;
    }
...
fn has_hooks(spec: &CodingAgentSpec, target_child_reports: bool) -> bool {
    spec.has(Capability::Hooks) || spec.has(Capability::OperatorNotify) || target_child_reports
}
```

#### `packages/tddy-session-activity/src/service/own_session_ssh_key.rs`
**Why**: Check how `SettleOwnSshKey` authenticates callers.
**Excerpt** (lines 47-55):
```rust
        let session_type = meta.session_type.as_deref().unwrap_or("");
        if !self.session_offers(session_type, Capability::OperatorNotify) {
            return Err(Status::failed_precondition(format!(
                "session_type {session_type:?} is not an agent session that declares operator_notify"
            )));
        }
        if !hook_token_matches(meta.hook_token.as_deref(), &req.hook_token) {
            return Err(Status::permission_denied("invalid hook_token"));
        }
```

#### `packages/tddy-tools/src/git_ssh.rs`
**Why**: Check how `tddy-tools git-ssh` routes requests and execs `ssh`.
**Excerpt** (lines 163-189, 235-242):
```rust
    let answer = match std::env::var_os("TDDY_SOCKET").map(std::path::PathBuf::from) {
        Some(socket) => {
            await_the_answer(&destination.host, request_ssh_key(Some(&socket), &request)).await
        }
        None => {
            let session = match crate::notify_cli::NotifySession::from_lookup(|name| {
                std::env::var(name).ok()
            }) { ... };
            await_the_answer(
                &destination.host,
                request_ssh_key_over_the_daemon(&session, &request),
            )
            .await
        }
    };
...
fn exec_ssh(args: &[String]) -> i32 {
    let mut command = std::process::Command::new("ssh");
    command.arg("-o").arg("BatchMode=yes");
    command.args(args);
    let error = command.exec();
```

#### `packages/tddy-session-tool-client/src/session_token.rs`
**Why**: Check why `tddy-tools send` failed `UNAUTHENTICATED` after 24 h.
**Excerpt** (lines 42-51):
```rust
static RENEWED_TOKEN: RwLock<Option<String>> = RwLock::new(None);

pub fn current_session_token() -> String {
    RENEWED_TOKEN
        .read()
        .ok()
        .and_then(|renewed| renewed.clone())
        .unwrap_or_else(|| std::env::var("TDDY_REMOTE_SESSION_TOKEN").unwrap_or_default())
}
```

### Findings

All root causes behind the reproduced `git-ssh` failure and the reported `TDDY_HOOK_TOKEN` / `tddy-tools send` symptoms are pinned to exact source locations. Ready for operator interview and decomposition approval (Step 1).


## Exploration 2: Proto, `SshKeyResponse` callers, target shim, and daemon-side token renewal seams — 2026-12-15

**Agent**: parent Grep/Glob/Read
**Scope**: `tddy-service`, `tddy-toolcall`, `tddy-host-roster`, `tddy-daemon-auth`, `tddy-session-split`, `tddy-session-tool-client`, `tddy-agent-launch`, `tddy-session-lifecycle`.

### Sequence

1. Grepped `SshKeyResponse::Ready` across `packages/` — found all 6 crates / 11 call sites.
2. Checked proto codegen scripts in `package.json`, `packages/tddy-client-web/package.json`, `packages/tddy-rust-typescript-tests/package.json` (`scripts/generated-code.sh write ...`).
3. Read `packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs` to check target shim tests.
4. Read `packages/tddy-daemon-auth/src/agent_token_renewal.rs` (`SessionTokens::renew_agent`).
5. Read `packages/tddy-session-split/src/split_session.rs` and `split_ports.rs` (`SplitSessions::session_tokens()`, `agent_session_token_for`).
6. Verified `<session_dir>` ownership and existing `0o600` files (`cli_route_launch.rs`, `cli_session_pointer.rs`).
7. Read `packages/tddy-session-lifecycle/tests/session_tool_env_acceptance.rs` and `cli_spec_features_acceptance.rs` to verify test harnesses and env invariants.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| rg | `SshKeyResponse::Ready` | `packages/` | `tddy-agent-launch/src/{session,target}_ssh_key.rs`, `tddy-tools/src/git_ssh.rs`, `tddy-session-activity/src/service/own_session_ssh_key.rs`, plus 4 test files |
| rg | `fn session_tokens` | `packages/tddy-session-split/src/` | `split_ports.rs:178` (`pub(crate) fn session_tokens`) |
| rg | `0o600` | `packages/tddy-agent-launch/src/` | `cli_session_pointer.rs:33`, `cli_route_launch.rs:25`, `host_session_socket.rs:12` |
| rg | `generated-code.sh` | `package.json`, `packages/*/package.json` | `scripts/generated-code.sh check` / `write packages/tddy-client-web` / `write packages/tddy-rust-typescript-tests` |

### Inspected files

#### `packages/tddy-daemon-auth/src/agent_token_renewal.rs`
**Why**: Confirm daemon-side renewal contract and refusal rules.
**Excerpt** (lines 58-87):
```rust
    pub fn renew_agent(
        &self,
        current: &str,
        session_id: &str,
    ) -> Result<RenewedAgentToken, AgentTokenRenewalRefusal> { ... }
```
Validates still-valid agent access token signed by this daemon for `session_id`; never revives an expired token; never uses `hook_token`.

#### `packages/tddy-session-split/src/split_ports.rs`
**Why**: Check whether `LaunchSessions` already reaches `SessionTokens` without new daemon wiring.
**Excerpt** (line 178):
```rust
    pub(crate) fn session_tokens(&self) -> Result<&tddy_daemon_auth::SessionTokens, Status>
```
Exposing a public helper on `SplitSessions` (e.g. `session_tokens_cloned(&self) -> Option<SessionTokens>` or `renew_agent_session_token`) lets `tddy-agent-launch` drive daemon-side renewal directly using its existing `split_sessions`, `task_registry`, and `fs` fields.

#### `packages/tddy-host-roster/tests/host_launch_tools_shim_acceptance.rs`
**Why**: Confirm existing contract for target `tddy-tools` shim.
**Excerpt** (lines 183-193):
```rust
fn an_unsupported_subcommand_fails_naming_that_it_is_not_on_a_target() {
    let (code, _stdout, stderr) = run(&world, &["frobnicate"], None);
    assert_ne!(code, 0);
    assert!(stderr.contains("not available on a target"), "{stderr}");
}
```
Delegating `git-ssh` (while keeping unsupported commands like `frobnicate` failing with `not available on a target`) preserves every existing shim assertion.

### Findings

- `n1` and `n2` have zero compile-time or behavioral dependencies on each other → two independent standalone Wave 1 PRs on `master`.
- Shared files touched in disjoint lines (`cli_agent_steps.rs`, `resumed_wiring.rs`, `opencode_cli_spawn.rs`, `resume.rs`) are noted in each node's `## Placement` and `## Boundaries`.
- Proto changes in `n1` (`SettleOwnSshKeyResponse.agent_socket = 3`) regenerate TS bindings cleanly via `scripts/generated-code.sh write packages/tddy-client-web` and `scripts/generated-code.sh write packages/tddy-rust-typescript-tests`.


## Exploration 3: Live reproduction of CLI token expiry in this orchestrated session — 2026-12-18

**Agent**: parent live shell reproduction
**Scope**: `tddy-tools send` in orchestrated session `01a2783d-7608-7231-a060-e3df58c1a3af` after a multi-day pause.

### Sequence

1. Ran `tddy-tools send --to 01a20f10-4a30-7df1-8c63-d12aec760d68 ...` from the shell in session `01a2783d-7608-7231-a060-e3df58c1a3af`.

### Findings

Exact stderr observed (exit 1):
```
tddy-tools send: tool rpc call: UNAUTHENTICATED: daemon mantas-udoo-ros refused the session token: it expired 49h 32m ago. An agent's tddy-tools renews its token while it runs; a token that expired anyway is replaced when the daemon resumes the session, so ask the operator to resume it
```

Confirms that short-lived `tddy-tools` CLI calls in an unmanaged local session receive no renewal and fail `UNAUTHENTICATED` once the immutable spawn-time `TDDY_REMOTE_SESSION_TOKEN` passes its 24 h TTL.
