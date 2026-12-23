# Initial Discovery: a supervised session's agent-facing files in the user's own home

**Changeset**: [2026-12-23-session-files-in-users-home.md](./2026-12-23-session-files-in-users-home.md)
**Date**: 2026-12-23
**Passes**: 1

## Combined Conclusions

- **Every session directory is the daemon's.** All ~40 callers of
  `tddy_daemon_kernel::user_paths::sessions_base_for_user` pass `Some(tddy_data_dir)`, so on a
  supervised host the session directory is `<daemon data>/sessions/<id>/`, created by the daemon's
  account (`nobody` on radxa-cm5-io, `tddy` on radxa in the 2026-12-22 audit). The daemon reads its
  own record there (`.session.yaml`, `changeset.yaml`, task logs) from dozens of call sites, so the
  whole directory cannot move into a `0700` user home without routing every listing through the
  supervisor.
- **Three agent-facing files are written into that daemon directory by the daemon, as the daemon:**
  1. the session pointer `session.json` (`0600`) — `cli_session_pointer::place_session_pointer_locally`;
  2. the `bin/tddy-tools` wrapper exec'ing `tddy-tools --session-file <pointer>` — same function;
  3. `agent-session-token` (`0600`), written at start/resume and rewritten by the renewal loop —
     `agent_token_renewal::write_session_token_file`, `RenewalLoop`, `TokenRenewalSite::resume`.
  The agent (running as the session user through `SpawnPty`) can execute the wrapper but cannot read
  the pointer or the token: exactly the radxa-cm5-io smoke failure.
- **The as-user route already exists and already writes this exact layout.** A CLI launch already
  holds the session user's shell (`cli_agent_steps::conversation::session_user_shell` →
  `tddy_session_split::service_util::supervised_shell_for_user`, an `OsUserShell` relayed by the
  supervisor; `None` on single-user hosts) and passes it as `as_user` to the slot-file writes and the
  worktree hook prep. And `slot_files_over_shell::place_session_pointer_through` writes the pointer
  and wrapper to `$HOME/.tddy/sessions/<id>/` through any `RemoteShell` — the ssh/coder target
  layout. The fix reuses that layout on this host, as the user.
- **The `/tmp/tddy-relay-*` directories are daemon-private by design.** `OsUserShell`'s
  `bind_private_relay_socket` and `coding_agent_relay::RelayEndpoint::socket_dir` are directories the
  *daemon* listens in for the *supervisor* (root) to connect to. The agent never connects to them and
  nothing in the agent's environment names them. Making them user-enterable would let a session user
  reach the daemon's relay sockets. They stay `0700` daemon-owned.
- **Out of this change's path, recorded:** headless conversations (`<daemon data>/headless/<id>`)
  are already *refused* for another OS user (`refuse_unless_daemon_user`); tool sessions
  (`tddy-coder --daemon` via `SpawnSession`) write their whole session record and logs into the
  daemon's data dir and chown credential files (`tddy-spawn/src/spawner.rs`), which needs the
  daemon-reads-user-records design (audit option (b)) — a separate fix; split/sandboxed agents run
  as the daemon's account today (audit B11) and keep their pointer local.
- **No claimed code issues** in the touched files. `opencode_cli_spawn.rs` (556 lines) and
  `opencode_cli_spawn/resume.rs` (605) and `svc_signal_delete_session.rs` (680) are already over
  budget: new code goes in `agent_session_home.rs`; call sites change by a line or two.

## Exploration 1: who writes a session's per-session files — 2026-12-23

**Agent**: parent Grep/Read
**Scope**: `tddy-daemon-kernel`, `tddy-agent-launch`, `tddy-spawn`, `tddy-session-split`,
`tddy-session-lifecycle`, `tddy-session-tool-client`, `tddy-remote-shell`, the audit on
`origin/docs/per-user/service-audit` (`plans/per-user-service-audit.md`).

### Sequence

1. `git show origin/docs/per-user/service-audit:plans/per-user-service-audit.md` — the 2026-12-22
   audit (§1c session directory, §3 "Session directory: decision needed").
2. Grep `fn sessions_base_for_user|fn session_dir_for|fn tddy_home` in `packages` — the resolver.
3. Read `packages/tddy-daemon-kernel/src/user_paths.rs` — resolver semantics.
4. Grep `agent-session-token|"session.json"|tddy-relay-|SESSION_POINTER` — the artifacts.
5. Read `packages/tddy-agent-launch/src/cli_session_pointer.rs`, `agent_token_renewal.rs` (1–460).
6. Read `packages/tddy-agent-launch/src/slot_files_over_shell.rs` — the target-side placement.
7. Read `packages/tddy-spawn/src/os_user_shell.rs` (1–120, 380–560) — the relay dir and backends.
8. Grep `tddy-relay|relay_socket_dir|socket_dir`; read `agent_tool_socket.rs`,
   `coding_agent_relay.rs` (55–110), `coding_agent_launcher.rs` (205–230).
9. Grep `sessions_base_for_user(` callers — 40 sites, all `Some(tddy_data_dir)`.
10. Grep `place_session_pointer(|PointerHost::|write_session_token_file(` call sites.
11. Read `session_hooks_worktree.rs` (1–140), `opencode_cli_spawn/start_steps.rs` (20–80),
    `opencode_cli_spawn.rs` (236–420), `cli_agent_steps/conversation.rs` (80–140),
    `tddy-session-split/src/service_util.rs` (90–140).
12. Read `tddy-session-tool-client/src/session_token.rs` (1–90) — how the agent reads the token.
13. Read `tddy-spawn/src/spawner.rs` (295–335, 800–870, 920–1000) — tool-session files.
14. Read `tddy-session-lifecycle/src/coding_agent_launcher/headless.rs` (40–200).
15. Read `split_session_pointers.rs`, `as_user_session_deletion.rs` (100–160),
    `svc_signal_delete_session.rs` (560–600), `svc_reattach_live_tmux_tabs.rs` (280–305).
16. Read `tddy-remote-shell/src/in_memory.rs`, `lib.rs` — the test double and `FileMode`.
17. `ls docs/dev/todo`, grep for per-user/session-pointer/token items; `ls` code-issues of
    `tddy-agent-launch`, `tddy-daemon-kernel`; grep `Claimed by:`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `sessions_base_for_user(` | `packages` | 40 callers, every one `Some(&tddy_data_dir)` |
| Grep | `agent-session-token\|"session.json"\|tddy-relay-` | `packages` | `agent_token_renewal.rs:31`, `session_pointer.rs:21`, `os_user_shell.rs:431` |
| Grep | `place_session_pointer(\|PointerHost::Local` | `packages` | `cli_session_pointer.rs:155,184`, `start_steps.rs:48`, `split_session_pointers.rs:37` |
| Grep | `begin_session_token_renewal(` | `packages` | `opencode_cli_spawn.rs:240`, `resumed_wiring.rs:76` |
| Grep | `session_user_shell(` | `packages` | start, resume, restore-tabs, sandboxed harness start/resume |
| Grep | `socket_dir` | `packages` | `RelayEndpoint::socket_dir` (daemon-private), `agent_tool_socket.rs` |
| Grep | `Claimed by:` | `tddy-agent-launch/docs/code-issues` | none |

### Inspected files

#### `packages/tddy-daemon-kernel/src/user_paths.rs`

**Why**: where a session directory resolves.
**Excerpt**:

```rust
pub fn sessions_base_for_user(os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(d) = config_dir {
        return Some(d.to_path_buf());
    }
    tddy_core::output::default_tddy_data_dir()
        .or_else(|| home_dir_for_user(os_user).map(|h| h.join(".tddy")))
}
```

#### `packages/tddy-agent-launch/src/cli_session_pointer.rs`

**Why**: the pointer and wrapper writer.
**Excerpt**:

```rust
        PointerHost::Local => {
            let path = place_session_pointer_locally(
                fs, pointer, placement.session_dir, placement.real_tddy_tools)?;
            Ok(Some(PlacedSessionPointer {
                bin_dir: Some(session_tools_bin_dir(placement.session_dir)),
                path, host: PointerHost::Local,
            }))
        }
// …
    fs.write_atomic(&path, &contents, Some(OWNER_ONLY_FILE))
```

#### `packages/tddy-agent-launch/src/slot_files_over_shell.rs`

**Why**: the target-side placement already writes the user-home layout through a shell.
**Excerpt**:

```rust
    let session_home = format!("{home}/.tddy/sessions/{session_id}");
    let pointer_path = format!("{session_home}/session.json");
    let bin_dir = format!("{session_home}/bin");
    exec_on_target(shell, &format!("mkdir -p {} {}", …)).await?;
    write_on_target(shell, &pointer_path, &bytes, FileMode::OwnerOnly).await?;
```

It resolves the wrapper's target with `command -v tddy-tools` on the target's login shell — right
for a target, wrong on this host, where the daemon resolves the agent's `tddy-tools`
(`cli_harness_jail::agent_tddy_tools`).

#### `packages/tddy-agent-launch/src/agent_token_renewal.rs`

**Why**: the token file writer, renewal loop and restart resume.
**Excerpt**:

```rust
pub fn write_session_token_file(fs: &dyn tddy_fs::Fs, session_dir: &Path, token: &str) … {
    let path = session_token_file_path(session_dir);
    fs.create_dir_all(session_dir)…;
    write_token_atomically(fs, &path, token)?;
// RenewalLoop::check_once — synchronous, through `fs`:
        if !self.fs.exists(&self.token_file) { … return false; }
```

#### `packages/tddy-session-tool-client/src/session_token.rs`

**Why**: how the agent's `tddy-tools` consumes the token file.
**Excerpt**:

```rust
pub const SESSION_TOKEN_FILE_ENV: &str = "TDDY_REMOTE_SESSION_TOKEN_FILE";
fn token_from_file(lookup: …) -> Option<String> {
    match std::fs::read_to_string(&path) { …
        Err(e) => { log::warn!("session token file {path} is not readable: {e}"); None }
```

#### `packages/tddy-session-split/src/service_util.rs`

**Why**: the existing as-user shell selection.
**Excerpt**:

```rust
pub fn supervised_shell_for_user(os_user: &str) -> Option<tddy_spawn::os_user_shell::OsUserShell> {
    let backend = supervised_spawn_backend()?.clone();
    if !is_cross_user(os_user) { return None; }
    let mut shell = tddy_spawn::os_user_shell::OsUserShell::new(os_user, backend);
```

#### `packages/tddy-spawn/src/os_user_shell.rs`

**Why**: the `/tmp/tddy-relay-*` directory.
**Excerpt**:

```rust
/// Bind a private relay socket for the supervisor to connect to: in a directory this process
/// owns, owner-only, as `coding_agent_relay` binds the daemon's coding-agent relays.
fn bind_private_relay_socket() -> io::Result<RelaySocket> {
    let dir = std::env::temp_dir().join(format!("tddy-relay-{}", std::process::id()));
    tddy_fs::DiskFs.create_dir_all_with_mode(&dir, 0o700)?;
```

#### `packages/tddy-session-lifecycle/src/coding_agent_launcher/headless.rs`

**Why**: headless conversations also write a pointer.
**Excerpt**:

```rust
        let program = agent.tool.binary.clone();
        self.refuse_unless_daemon_user(launch, &program.to_string_lossy())?;
```

#### `packages/tddy-spawn/src/spawner.rs`

**Why**: tool sessions' per-session files.
**Excerpt**:

```rust
/// … When spawning as another OS user … logs live under the daemon-owned
/// `<tddy_data_dir>/sessions/<session_id>/logs` so the daemon never writes into the user's repo.
// write_owner_only_session_file: create as daemon, then
        if unsafe { libc::chown(c_path.as_ptr(), target.uid, target.gid) } != 0 {
```

### Findings

See Combined Conclusions; this is the only pass.
