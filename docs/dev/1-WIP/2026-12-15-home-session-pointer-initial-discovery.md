# Initial Discovery: Move Session Pointers to tddy Home and Remove Repo .tddy/session.json (n4 / n108)

**Changeset**: [2026-12-15-home-session-pointer.md](./2026-12-15-home-session-pointer.md)
**Date**: 2026-12-15
**Passes**: 2

## Combined Conclusions

### Operator Architectural Decision (2026-12-15)

- **`.tddy/session.json` inside repositories goes away completely.** No session pointer file is written in any git repository or worktree; all per-session pointer files live under `<tddy_home>` (`<tddy_data_dir>/sessions/<session_id>/session.json`, `<tddy_data_dir>/headless/<conv>/session.json`, and target `$HOME/.tddy/sessions/<session_id>/session.json`).
- **Per-session `PATH` wrapper (Option B):** Each session writes an executable wrapper `<tddy_home>/sessions/<session_id>/bin/tddy-tools` (`exec '<real_tddy_tools>' --session-file '<tddy_home>/sessions/<session_id>/session.json' "$@"`) and prepends `<tddy_home>/sessions/<session_id>/bin` to the agent's `PATH`. This preserves zero `TDDY_*` env vars on agent processes, zero `.tddy/session.json` in repositories, and zero upward directory walking. MCP servers receive explicit env vars (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SOCKET`) or `--session-file` directly in their MCP registration.
- **Startup sweep scope (Option 1):** `n109` sweeps dead-owner `session.json` files strictly under `<tddy_data_dir>/sessions/` and `<tddy_data_dir>/headless/` (never touches git repos).
- **Startup refusal logging:** `n110` routes all `tddy-tools` startup refusals through a dedicated helper that writes to both stderr and `TDDY_TOOLS_LOG_FILE` without duplicating stderr when no log file is configured.

### Packages in play (final wave-sorted streak order)

| Label | Queue Item | Node Concern | Packages Touched |
|---|---|---|---|
| `n1` | `n107` | `tddy-tools` resolves from `--socket`, `--session-file`, or environment (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SOCKET`, `TDDY_SESSION_ID`) before any pointer walk | `tddy-agent-backend` (`src/session_pointer.rs`), `tddy-tools` (`src/session_source.rs`, `tests/session_source_unit.rs`), `tddy-tools-cli` (`src/main.rs`, `tests/session_source_env.rs`) |
| `n2` | `n109` | Daemon sweeps dead-owner `session.json` files under `<tddy_data_dir>/sessions/` and `<tddy_data_dir>/headless/` before serving or resuming agents | `tddy-agent-launch` (`src/session_pointer_sweep.rs`, `src/lib.rs`, `tests/session_pointer_sweep.rs`), `tddy-daemon` (`src/runtime/last_run_sweep.rs`, `tests/startup_session_pointer_sweep.rs`, `tests/test_placement.rs`) |
| `n3` | `n110` | `tddy-tools` logs why it refused to start to `TDDY_TOOLS_LOG_FILE` via a startup-refusal helper (standalone) | `tddy-tools-cli` (`src/main.rs`, `tests/startup_refusal_logging.rs`) |
| `n4` | `n108` | Move all 4 session-pointer writers into `<tddy_home>` with per-session `bin/tddy-tools --session-file` wrapper on `PATH`, and remove repo `.tddy/session.json` + upward directory walk | `tddy-agent-backend` (`src/session_pointer.rs`, `src/turn_files.rs`, `src/backend/spec_headless.rs`), `tddy-agent-launch` (`src/cli_session_pointer.rs`, `src/slot_files_over_shell.rs`, `src/launch_manifest.rs`, `src/split_session_pointers.rs`, `src/opencode_cli_spawn/`), `tddy-session-split` (`src/split_session.rs`, `src/svc_spawn_split_agent/`), `tddy-session-lifecycle` (`src/coding_agent_launcher/headless.rs`), `tddy-tools` (`src/session_source.rs`) |
| `n5` | `n111` | Cross-session and cross-project failure isolation: per-entry error isolation in startup sweeps + E2E isolation suite over `n1`+`n2`+`n4` | `tddy-coding-subagent` (`src/launcher.rs`), `tddy-changeset` (`src/session_work_queue.rs`), `tddy-daemon` (`Cargo.toml` dev-dep `tddy-workspace-bins`, `tests/session_isolation.rs`, `tests/test_placement.rs`) |

### State A summary

1. **Pointer upward walk (`packages/tddy-agent-backend/src/session_pointer.rs:175-201`)**: `find_session_pointer_on(fs, start)` iterates `start.ancestors()` all the way to `/`, reading `<dir>/.tddy/session.json`. It never stops at `.git` (directory or file). Linked worktrees — including project-home worktrees at `<repo>/.worktrees/<project>/homes/<id>` — live inside the parent repo checkout and have a `.git` file at their root. Because project-home sessions write no pointer of their own (`agent_notify_unless_role` gives standing-role sessions no notify env, and `session_pointer_of` returns `None` when both `TDDY_SOCKET` and `notify` are empty), the walk crosses out of the worktree into `<repo>/.tddy/session.json`.
2. **Session source resolution (`packages/tddy-tools/src/session_source.rs:113-162`)**: `resolve_session(explicit_socket, cwd, env)` checks (1) `--socket`, (2) `find_session_pointer(cwd)` (where `Invalid`, `OwnerGone`, and `SocketMissing` are fatal `UnreadablePointer` errors, never skipped), (3) `TDDY_SOCKET`. It ignores `TDDY_REMOTE_SESSION_ID`, `TDDY_REMOTE_DAEMON_SOCKET`, `TDDY_SANDBOX_TOOL_IPC`, and `TDDY_SESSION_ID`, and runs the pointer walk before checking the environment. Consequently, daemon-launched `tddy-tools --mcp` servers (whose `claude-mcp-config.json` already provides `TDDY_REMOTE_*` or `TDDY_SANDBOX_TOOL_IPC`) either crash before MCP `initialize` when an ancestor checkout has a dead-owner pointer, or silently adopt another session's `TDDY_REPO_DIR` and `notify` credentials (`TDDY_SESSION_ID`, `TDDY_HOOK_TOKEN`) when the ancestor pointer is alive — widening `PermissionServer::allowed_dirs()` pre-allow rules (`packages/tddy-tools/src/server.rs:380-388`) and leaking identity across sessions.
3. **Daemon startup sweep (`packages/tddy-daemon/src/runtime/mount_host.rs:276`, `last_run_sweep.rs:29-38`)**: `runtime::build` calls `sweep_what_the_last_run_left(config, tddy_data_dir)` strictly before the `DaemonSessionHost` is mounted, served, or runs `reattach_live_tmux_tabs` / resumes agents. Today `sweep_what_the_last_run_left` runs only `sweep_headless_files_left_by_this_daemon` and `drop_old_project_stack_records`; it does not sweep `.tddy/session.json` pointers left behind by a hard-stopped daemon. Both `sweep_headless_dirs_on` (`packages/tddy-coding-subagent/src/launcher.rs:157-184`) and `drop_old_project_stack_records_on` (`packages/tddy-changeset/src/session_work_queue.rs:243-264`) also short-circuit with `?` on the first per-entry I/O error rather than isolating failures per session/project.
4. **`tddy-tools` startup refusal logging (`packages/tddy-tools-cli/src/main.rs:170-233`)**: `init_logging()` sets up `env_logger` (default level `warn`) writing to `TDDY_TOOLS_LOG_FILE` via `LogFile` (which appends per record via `tddy_fs::DiskFs::append`). However, `main()` handles `Err(unreadable)` with `eprintln!("tddy-tools: {unreadable}"); std::process::exit(1);` without logging to `log::error!`, and errors returned from `run(args)` / `run_mcp_server()` or `Args::parse()` also exit without writing to `TDDY_TOOLS_LOG_FILE`.

### Architectural constraints & invariants discovered

- **`tddy-daemon` is wiring-only** (`packages/tddy-daemon/AGENTS.md`, `tests/unbundle_endpoint.rs`): No new production module may be added to `tddy-daemon/src/` without updating the endpoint whitelist; sweep logic belongs in `tddy-agent-launch` and is wired in `packages/tddy-daemon/src/runtime/last_run_sweep.rs`.
- **`tddy-daemon` test placement & dependency ratchets**:
  - `packages/tddy-daemon/tests/test_placement.rs` (`BELONGS_HERE`) enforces a strict whitelist of integration test files in `packages/tddy-daemon/tests/` — every new suite added there must exercise `tddy_daemon` itself (`runtime::build`) and be registered in `BELONGS_HERE`.
  - `packages/tddy-daemon/tests/unbundle_tools_dependency_dropped.rs` forbids `tddy-tools` anywhere in `packages/tddy-daemon/Cargo.toml`. Cross-binary tests use `tddy-workspace-bins::workspace_bin("tddy-tools")` instead.
- **Filesystem port ratchet** (`packages/*/tests/fs_port.rs`): Every crate in scope enforces `tddy_fs::Fs` for all production filesystem access — no direct `std::fs` in `src/`.
- **`mount_host.rs` is over budget (534 / 500 lines)**: Because `mount_host.rs:276` already calls `sweep_what_the_last_run_left(config, tddy_data_dir)`, wiring the pointer sweep inside `last_run_sweep.rs` touches zero lines in `mount_host.rs`.

### Step 2b Deferred-Work Cross-Check

- **Claimed code issues**: None in any affected package.
- **Open code issues in touched files**: None in `session_pointer.rs`, `session_source.rs`, `last_run_sweep.rs`, `cli_session_pointer.rs`, `launcher.rs`, `session_work_queue.rs`, or `tddy-tools-cli/src/main.rs`. (`tddy-tools-cli` has no `docs/code-issues/` directory — not analyzed.) `mount_host.rs` has `oversized-file-mount-host.md` and `complexity-mount-host-build-session-host.md` (both unclaimed); we do not touch `mount_host.rs`.
- **Relevant `docs/dev/todo/` entries**:
  - `2026-12-08-mount-host-over-the-file-budget.md` & `2026-12-11-mount-host-split-after-hard-stop.md`: Unrelated/avoided — `n109` wires in `last_run_sweep.rs`, not `mount_host.rs`.
  - `2026-11-29-legacy-shared-home-worktrees-are-left-for-the-operator.md`: Unrelated (concerns deleting legacy shared `home/` worktrees, not session pointers).
  - `2026-11-07-ssh-agent-launch-remote-pointer-owner.md` (already removed/resolved; remote targets now record remote agent pid).
- **Active `docs/dev/1-WIP/` conflicts**: None overlap session pointers, `session_source.rs`, `last_run_sweep.rs`, or `tddy-tools-cli/src/main.rs`.

## Exploration 1: Session pointers, resolution, daemon startup sweep, and logging — 2026-12-15

**Agent**: parent Grep/Glob/Read
**Scope**: `tddy-agent-backend`, `tddy-tools`, `tddy-tools-cli`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon`, `tddy-coding-subagent`, `tddy-changeset`, `tddy-session-split`, `docs/dev/changesets/`, `docs/dev/todo/`, `packages/*/docs/code-issues/`, `docs/ft/`

### Sequence

1. Read incident report `/home/mantas/.tddy/sessions/01a2783d-4fa7-79a3-bd80-3020830307e4/artifacts/attachments/tddy-tools-mcp-connection-closed-report.md` — understand root causes §2a–§2c and proposed fixes.
2. Read `docs/dev/changesets/2026-11-07-session-pointer-ownership.md`, `2026-11-07-split-remote-env-via-pointer.md`, `2026-11-05-agent-tools-headless-driver.md` — establish session pointer design history and invariants.
3. Read `packages/tddy-agent-backend/src/session_pointer.rs`, `packages/tddy-agent-backend/src/turn_files.rs`, `packages/tddy-agent-backend/tests/session_pointer.rs`, `packages/tddy-agent-backend/README.md`, `packages/tddy-agent-backend/docs/architecture.md` — inspect `find_session_pointer_on`, `SessionPointer`, `SessionPointerOwner`.
4. Read `packages/tddy-tools/src/session_source.rs`, `packages/tddy-tools/tests/session_source_unit.rs`, `packages/tddy-tools/docs/session-resolution.md`, `packages/tddy-tools/README.md`, `packages/tddy-tools/src/cli.rs`, `packages/tddy-tools/src/server.rs`, `packages/tddy-tools/src/notify_cli.rs`, `packages/tddy-session-tool-client/src/lib.rs` — inspect resolution order, env vars, `adopt_session`, and `PermissionServer::allowed_dirs`.
5. Read `packages/tddy-tools-cli/src/main.rs`, `packages/tddy-tools-cli/README.md`, `packages/tddy-tools-cli/tests/session_pointer_submit.rs`, `cli_integration.rs`, `mcp_stdio_dynamic_tools_acceptance.rs`, `notify_cli_acceptance.rs` — inspect `init_logging`, `LogFile`, `main` refusal handling, and binary test patterns.
6. Read `packages/tddy-agent-launch/src/cli_session_pointer.rs`, `notify_env.rs`, `split_session_pointers.rs`, `svc_signal_delete_session.rs`, `packages/tddy-session-split/src/split_session.rs` — inspect pointer placement, removal, split context dir (`<session_dir>/context`), and project-home role exclusion.
7. Read `packages/tddy-daemon/AGENTS.md`, `src/runtime.rs`, `src/runtime/mount.rs`, `src/runtime/mount_host.rs`, `src/runtime/last_run_sweep.rs`, `src/runtime/tasks.rs`, `tests/startup_stack_migration_acceptance.rs`, `tests/unbundle_endpoint.rs`, `tests/test_placement.rs`, `packages/tddy-daemon-kernel/src/user_paths.rs` — inspect startup sweep hook and daemon architectural guard tests.
8. Read `packages/tddy-session-lifecycle/src/connection_service/svc_reattach_live_tmux_tabs.rs`, `packages/tddy-session-lifecycle/src/coding_agent_launcher/headless.rs`, `packages/tddy-coding-subagent/src/launcher.rs`, `packages/tddy-changeset/src/session_work_queue.rs`, `packages/tddy-changeset/src/session_metadata.rs` — inspect session/project enumeration and existing startup sweeps.
9. Scanned `packages/*/docs/code-issues/` and `docs/dev/todo/` and `docs/ft/` — Step 2b deferred-work cross-check and product-area identification.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `find_session_pointer\|resolve_session\|SessionPointer` | `packages/` | `session_pointer.rs:168`, `session_source.rs:113`, `cli_session_pointer.rs:38`, `split_session_pointers.rs:20` |
| Grep | `sweep_what_the_last_run_left` | `packages/` | `mount_host.rs:276`, `last_run_sweep.rs:29` |
| Grep | `TDDY_REMOTE_SESSION_ID\|TDDY_TOOLS_LOG_FILE` | `packages/` | `tddy-session-tool-client/src/lib.rs:235`, `tddy-tools-cli/src/main.rs:173` |
| Grep | `Claimed by:` | `packages/*/docs/code-issues/` | None in affected packages |
| Grep | `tddy-workspace-bins` | `packages/*/Cargo.toml` | `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-integration-tests`, `tddy-e2e` |
| Glob | `packages/*/tests/fs_port.rs` | `packages/` | Present in every affected crate |

### Inspected files

#### `packages/tddy-agent-backend/src/session_pointer.rs`

**Why**: Check how the upward directory walk searches for `.tddy/session.json`.
**Excerpt** (lines 175–201):

```rust
pub fn find_session_pointer_on(
    fs: &dyn tddy_fs::Fs,
    start: &Path,
) -> Result<Option<(PathBuf, SessionPointer)>, SessionPointerError> {
    for dir in start.ancestors() {
        let path = dir.join(SESSION_POINTER_FILE);
        let text = match fs.read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotADirectory => continue,
            Err(e) => return Err(SessionPointerError { path, reason: e.to_string() }),
        };
        return match serde_json::from_str::<SessionPointer>(&text) {
            Ok(pointer) => Ok(Some((path, pointer))),
            Err(e) => Err(SessionPointerError { path, reason: e.to_string() }),
        };
    }
    Ok(None)
}
```

#### `packages/tddy-tools/src/session_source.rs`

**Why**: Check resolution order and which environment variables are recognized.
**Excerpt** (lines 113–162):

```rust
pub fn resolve_session(
    explicit_socket: Option<&Path>,
    cwd: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<ResolvedSession, SessionNotFound> {
    if let Some(socket) = explicit_socket {
        return Ok(ResolvedSession { /* ... */ source: SessionSource::Arg });
    }
    let pointer = tddy_core::session_pointer::find_session_pointer(cwd)...?;
    if let Some((path, pointer)) = pointer {
        if let Some(cause) = unusable_on_this_host(&pointer) {
            return Err(SessionNotFound::UnreadablePointer { path, cause });
        }
        return Ok(ResolvedSession { /* ... */ source: SessionSource::PointerFile(path) });
    }
    match env(SOCKET_VARIABLE).filter(|socket| !socket.is_empty()) {
        Some(socket) => Ok(ResolvedSession { /* ... */ source: SessionSource::Env }),
        None => Err(SessionNotFound::Nowhere { cwd: cwd.to_path_buf() }),
    }
}
```

#### `packages/tddy-tools-cli/src/main.rs`

**Why**: Check logging initialization and startup refusal handling.
**Excerpt** (lines 170–233):

```rust
fn init_logging() {
    let mut builder =
        env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"));
    if let Some(path) = std::env::var_os("TDDY_TOOLS_LOG_FILE") {
        if !path.is_empty() {
            match LogFile::open(&path) {
                Ok(file) => { builder.target(env_logger::Target::Pipe(Box::new(file))); }
                Err(e) => { eprintln!("tddy-tools: cannot open TDDY_TOOLS_LOG_FILE {path:?}: {e}; logging to stderr"); }
            }
        }
    }
    let _ = builder.try_init();
}

fn main() -> Result<()> {
    init_logging();
    let args = Args::parse();
    match tddy_tools::session_source::resolve_current_session(args.socket.as_deref()) {
        Ok(session) => tddy_tools::session_source::adopt_session(&session),
        Err(tddy_tools::session_source::SessionNotFound::Nowhere { .. }) => {}
        Err(unreadable) => {
            eprintln!("tddy-tools: {unreadable}");
            std::process::exit(1);
        }
    }
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(run(args))
}
```

#### `packages/tddy-daemon/src/runtime/last_run_sweep.rs`

**Why**: Check the daemon startup sweep hook executed before anything serves or resumes.
**Excerpt** (lines 29–38):

```rust
pub(super) fn sweep_what_the_last_run_left(config: &DaemonConfig, tddy_data_dir: &std::path::Path) {
    sweep_headless_files(config, tddy_data_dir);
    match tddy_core::session_work_queue::drop_old_project_stack_records(
        &tddy_data_dir.join("projects"),
    ) {
        Ok(0) => {}
        Ok(dropped) => log::info!("dropped the old stack records of {dropped} project(s)"),
        Err(e) => log::error!("could not drop the old project stack records: {e}"),
    }
}
```

### Findings

- All four root causes from the Desktop relaunch incident report are verified directly in `HEAD` (`86baeb24d`).
- `n107`, `n108`, `n109`, and `n110` have zero code dependencies on one another; `n111` depends on the behaviour of `n107`, `n108`, and `n109` (and not `n110`).
- Wiring `n109`'s sweep inside `tddy-daemon/src/runtime/last_run_sweep.rs` (backed by a library module in `tddy-agent-launch`) respects `tddy-daemon/AGENTS.md`, `unbundle_endpoint.rs`, and avoids touching oversized `mount_host.rs`.
- `n111` can also fix per-entry error isolation in `sweep_headless_dirs_on` and `drop_old_project_stack_records_on` and host the end-to-end multi-session / multi-project isolation suite in `packages/tddy-daemon/tests/session_isolation.rs` (registered in `test_placement.rs` and invoking the `tddy-tools` binary via `tddy-workspace-bins`, preserving `unbundle_tools_dependency_dropped.rs`).


## Exploration 2: All 4 SessionPointer writers & env-allow-list invariants — 2026-12-15

**Agent**: parent Grep/Read
**Scope**: All production writers of `SESSION_POINTER_FILE`, `agent_env.rs`, `tddy-host-roster::shim`, `exec_shell_no_tddy_env.rs`

### Sequence

1. Grep `write_session_pointer|place_session_pointer|manifest_file_of_session_pointer|split_session_pointer|SESSION_POINTER_FILE` across `packages/` (excluding tests) — enumerate every production writer of `.tddy/session.json`.
2. Read `packages/tddy-agent-backend/src/agent_env.rs`, `tests/agent_env_allow_list.rs`, and `packages/tddy-tool-engine/tests/exec_shell_no_tddy_env.rs` — verify zero-`TDDY_*` allow-list invariants.
3. Read `packages/tddy-host-roster/src/shim.rs` and `docs/dev/changesets/2026-12-13-host-launch-tools-shim.md` — review the existing per-session `PATH` wrapper pattern.
4. Read `packages/tddy-agent-backend/src/backend/spec_headless.rs:320-420`, `packages/tddy-session-lifecycle/src/coding_agent_launcher/headless.rs:120-210`, `packages/tddy-agent-launch/src/opencode_cli_spawn/start_steps.rs`, `packages/tddy-agent-launch/src/slot_files_over_shell.rs`, and `packages/tddy-session-split/src/svc_spawn_split_agent/launch.rs:40-130` — map exact seams for migrating each of the 4 writers to `<tddy_home>` + per-session `bin/tddy-tools --session-file`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|---|---|---|---|
| Grep | `write_session_pointer\|place_session_pointer\|manifest_file_of_session_pointer\|split_session_pointer\|SESSION_POINTER_FILE` | `packages/` (production) | Only 4 writer families: `tddy-agent-launch` (CLI local + remote), `tddy-agent-backend` (`spec_headless` + `turn_files`), `tddy-session-split` + `split_session_pointers`, `tddy-session-lifecycle` (`headless.rs`) |

### Inspected files

#### `packages/tddy-agent-backend/src/backend/spec_headless.rs`

**Why**: Check where headless workflow turns write the pointer and compute child `PATH`.
**Excerpt** (lines 355–364):

```rust
let invocation = self.renderer.render(&turn)?;
let env = self.child_env(&invocation, &request)?;
let mut files: Vec<(PathBuf, Vec<u8>)> = temp_system_prompt.into_iter().collect();
files.extend(invocation.files.iter().cloned());
let mut turn_files = TurnFiles::write(&files, &workdir)?;
if let Some(pointer) = turn_pointer(&request, &workdir) {
    turn_files.write_session_pointer(&workdir, &pointer)?;
}
```

#### `packages/tddy-session-lifecycle/src/coding_agent_launcher/headless.rs`

**Why**: Check how inline-MCP Codex headless conversations write their pointer.
**Excerpt** (lines 140–155):

```rust
let pointer = SessionPointer {
    socket: None,
    repo_dir: launch.worktree.clone(),
    session_dir: None,
    remote: server_env.into_iter().collect(),
    notify: std::collections::BTreeMap::new(),
    owner: Some(SessionPointerOwner::this_process()),
};
let path = scratch_dir.join(SESSION_POINTER_FILE);
```

#### `packages/tddy-agent-launch/src/slot_files_over_shell.rs`

**Why**: Check how remote/SSH targets place the pointer and git-exclude it.
**Excerpt** (lines 37–70):

```rust
pub async fn place_session_pointer_through(
    shell: &dyn RemoteShell,
    pointer: &SessionPointer,
    worktree: &Path,
) -> Result<PathBuf, Status> {
    // Runs git info/exclude on worktree and writes worktree/.tddy/session.json
}
```

### Findings

- All 4 writers have a per-session directory under `<tddy_home>` (`session_dir` for CLI & split sessions and headless turns with a session dir; `scratch_dir` under `<tddy_data_dir>/headless/<conv>/` for headless Codex conversations; `$HOME/.tddy/sessions/<session_id>/` on remote targets; temp scratch dir for standalone headless turns without `session_dir`).
- Writing `<session_dir>/session.json` (`0600`) + `<session_dir>/bin/tddy-tools` (`0755`, `exec '<tddy-tools>' --session-file '<session_dir>/session.json' "$@"`) and prepending `<session_dir>/bin` to the agent's `PATH` keeps zero `TDDY_*` env vars on the agent, zero `.tddy/session.json` in any repo, and zero `info/exclude` mutations.
