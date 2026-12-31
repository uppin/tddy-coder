# flat-t4 n53: agent launch and the host tools use the api of the hosts roster (#flat-t4 53)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-host-roster` gets an api: the entries and launch scripts of a roster as values, a port for the roster and a port that reads
  the cached launch scripts.
- `tddy-daemon-rpc` serves the host tools over the roster port. `tddy-agent-launch` decides how a target is launched over the scripts
  port. Neither names `tddy-host-roster` any more, tests included.
- What both sides compute from text (the keys and hashes of scripts, the `tddy-tools` shim, the example scripts) goes to a library part.
- No behaviour changes in a daemon: each port method calls the function that is called today.

## Rows cut

| Row | From | To |
|---|---|---|
| P18 | `tddy-agent-launch` | `tddy-host-roster` |
| P137 | `tddy-daemon-rpc` | `tddy-host-roster` |

P19 and P138 (the same two crates -> `tddy-host-service`) stay with n24b, though the same files name that crate.

## How large it is

Counted by grep on `4cf246d3b`:

| What | P18 | P137 |
|---|---|---|
| Production files that name the crate | 4 (`launch_manifest.rs`, `shim_install.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/resume.rs`) | 1 (`exec_tool/host_tools.rs`) |
| Suites of the crate that name it | 5, a path edit each | 1 (`host_tools_acceptance`, 782 lines, 15 tests), which moves |
| Production sites to wire | 1 (`mount_host.rs`) | 1 (`mount.rs`), which already passes the roster |
| Files that build a `DaemonSessionHost` | 142 | none affected |
| Suites that reach the new port at run time | 8 (step 4) | the one that moves |

**P137 can be done with compile checks**: a constructor argument changes its type, and the compiler finds each use. **P18 needs suites
run**: a host without the scripts port compiles, and refuses a launch on a target at run time. All eight suites that would show it are tagged
`host-tools`. CI runs them in `Rust tests with host tools`, **which is not a required check**, so whoever lands this reads that job.
Two builders of hosts serve the eight, so the edit is small. An implementer who may only compile leaves the runs to CI and says so.

## Boundaries

- Classes touched: `tddy-host-roster`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle` (deep modules); `tddy-daemon` (wiring);
  `whole` parts of `tddy-session-lifecycle` and `tddy-daemon-rpc` (tests only).
- New: `//packages/tddy-host-roster/api:api` (interface) and `tddy-host-roster/scripts` (library `tddy-host-roster-scripts`, with a row in
  `crates.json`). No new external crate: `sha2`, `serde` and `async-trait` are used by the crate today. No new allowlist row.
- The api depends on `//packages/tddy-host-service/api:api` (`HostLifecycleState`, `RosterCaller`), as the crate does. The library depends on
  `tddy-ssh-key-login-run` (library), for `shell_single_quote`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, `HostRosterPort` of `tddy-host-service`. `shim_install.rs` and
  `launch_manifest.rs` name `RemoteShell` as they do now.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-host-roster` | 2,734 / 2,135 | 2,170 / 2,110 |
| `tddy-host-roster:api` | - | 270 / 0 |
| `tddy-host-roster/scripts` | - | 370 / 25 |
| `tddy-agent-launch` | 36,255 / 20,762 (over the limit) | 36,270 / 20,790 |
| `tddy-daemon-rpc` | 26,915 / 28,644 (over the limit) | 26,915 / 27,930 |
| `tddy-daemon-rpc/whole/worktree-tests` | 0 / 5,652 | 0 / 6,370 |
| `tddy-session-lifecycle` | 20,428 / 39,605 (over the limit) | 20,455 / 39,610 |

  The packages over the limit gain about 30 lines of injection or less. Splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 53
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/host-roster-api`
**Why standalone:** its need (#1589) is on `master`.

## Dependencies

It needs no open PR. P18 lands best after **#1641, #1652 and #1651**, whose edits in the shared files are larger. Files expected to overlap
(for #1641, #1642 and #1651, which hold only their plans today, read from their changesets):

| PR | Files |
|---|---|
| #1641 (n70) | `launch_ports.rs`, `opencode_cli_spawn.rs`, `handler_state.rs`, `mount_host.rs`, `whole/wiring-tests` of `tddy-session-lifecycle`; it **moves** `tests/host_launch_delivery_acceptance.rs`, one of the five suites with a path edit |
| #1651 (n43) | `launch_ports.rs`, `cli_branch_starts.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`; it moves `target_git_key_session_acceptance` and `orchestrator_target_start_acceptance` |
| #1652 (n34) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, `tests/agent_registry_support/mod.rs`, `BUILD.bazel` of the three crates and of `tddy-daemon-rpc/whole/worktree-tests`, root `BUILD.bazel` |
| #1642 (n70b) | `svc_host_groups.rs`, `BUILD.bazel` of `tddy-daemon-rpc`, `mount.rs`, `mount_host.rs`. It does not touch `exec_tool/host_tools.rs` |
| #1655 (n37b) | `launch_ports.rs`, `cli_branch_starts.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, `test_util.rs`, `tests/agent_registry_support/mod.rs`. Do not run it beside this node |

The part for P137 (steps 1, 2 and 3) shares only manifests and one line of `mount.rs` with them, and can be done first.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P18.json` and `P137.json` are deleted. `guard_test` then fails on exactly those two edges.
- No stubs are pushed.

## Green wave

After #1651. One lane.

## Plan

### 1. The library part, `packages/tddy-host-roster/scripts`

Moves as it is, with its unit tests:

| Item | From |
|---|---|
| `LAUNCH_BIN_DIR: &str`, `START_SCRIPT_NAME: &str` | `install.rs` |
| `launch_script_sha256(body: &str) -> String`, `repo_key_for(clone_url: &str) -> String` | `model.rs` |
| `TDDY_TOOLS_SHIM_NAME`, `shim_dir_in_worktree(worktree: &Path) -> PathBuf`, `tddy_tools_shim(hook_token: &str, hook_log_path: &str, messages_path: &str) -> String` | `shim.rs`, `shim_script.sh` |
| `CODER_EXAMPLE`, `SSH_EXAMPLE` | `examples.rs` |

`example_launch_script(kind)` stays in the crate: it chooses an example by a value of the api, which a library may not name.
`tddy-host-roster` does not re-export the library; its own suites name it.

### 2. The api, `packages/tddy-host-roster/api`

- `roster_values`: `RosterHostKind`, `RosterOrigin`, `RosterEntry`, `HostDisk`, `DiskReading`, `Reachability`, `RunningTaskRef`, `RosterHostView`,
  `RosterError` with its `Display`.
- `launch_scripts`: `HostLaunchScript` with `is_installed`, `HostLaunchScriptSet`, `WorktreeLaunchScriptSet` (their `serde` form is the
  file's, so it does not change), and

```rust
/// The launch scripts cached in a tddy home, for a launch to read.
pub trait CachedLaunchScripts: Send + Sync {
    /// The sets cached per host. `Err` when the file cannot be read or parsed, never an empty answer.
    fn host_scripts(&self, tddy_home: &Path) -> Result<Vec<HostLaunchScriptSet>, RosterError>;
    /// The sets cached per host and repository. `Err` as above.
    fn worktree_scripts(&self, tddy_home: &Path) -> Result<Vec<WorktreeLaunchScriptSet>, RosterError>;
}
```

- `session_roster`: the methods of `HostRoster` that the host tools call, with the signatures they have:

```rust
#[async_trait]
pub trait SessionHostsRoster: Send + Sync {
    async fn entries(&self, caller: &RosterCaller, session_id: &str) -> Result<Vec<RosterEntry>, RosterError>;
    async fn view(&self, caller: &RosterCaller, session_id: &str) -> Result<Vec<RosterHostView>, RosterError>;
    async fn add(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<RosterEntry, RosterError>;
    async fn remove(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<bool, RosterError>;
    async fn put_launch_script(&self, caller: &RosterCaller, session_id: &str, host_id: &str, name: &str, body: &str) -> Result<HostLaunchScript, RosterError>;
    async fn launch_script_set(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<HostLaunchScriptSet, RosterError>;
    async fn launch_script_example(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<(&'static str, RosterHostKind), RosterError>;
    async fn install_launch_scripts(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<(Vec<HostLaunchScript>, String), RosterError>;
    async fn probe_launch_scripts(&self, caller: &RosterCaller, session_id: &str, host_id: &str) -> Result<String, RosterError>;
    async fn put_worktree_launch_script(&self, caller: &RosterCaller, session_id: &str, host_id: &str, repo: &str, name: &str, body: &str) -> Result<(HostLaunchScript, String), RosterError>;
    async fn worktree_launch_script_set(&self, caller: &RosterCaller, session_id: &str, host_id: &str, repo: &str) -> Result<WorktreeLaunchScriptSet, RosterError>;
}
```

- `put_worktree_launch_script` has seven parameters with `self`, which is clippy's limit, as the method has today.
- `HostRoster` implements `SessionHostsRoster` and `LaunchScriptStore` implements `CachedLaunchScripts`, each method one call. The inherent methods stay, for
  `tddy-daemon`, `RosterPort` and the crate's suites.
- Stay in the crate: `RosterRecord`, `ManualHost`, `AutoHost`, `HostDescription`, `RosterUpdate`, `LaunchScriptRecord`, and its own ports (`HostDirectory`, `DiskProbe`,
  `ShellForHost`, `RosterClock`, `RosterSessionSource`). Only the wiring implements those.

### 3. `tddy-daemon-rpc` (P137)

- `exec_tool/host_tools.rs`: `HostToolSources` and `DaemonHostTools` hold `Arc<dyn SessionHostsRoster>`; the values come from the api. The eleven calls keep
  their form. `exec_tool.rs` and `families.rs` do not change.
- `tddy-daemon/src/runtime/mount.rs` (261): `served.host_roster.clone()` in place of `Arc::clone(&served.host_roster)`, so that the argument coerces.
- `tests/host_tools_acceptance.rs` builds a real roster over fakes, so it **moves** to `whole/worktree-tests`. That part has every crate it uses. It has
  `tddy-host-roster` already, which no suite there names today.

### 4. `tddy-agent-launch` (P18)

| File | Today | Becomes |
|---|---|---|
| `launch_manifest.rs` | `gate_for_launch`, `cached_script_for_launch`, `worktree_scripts_for_launch` take `&LaunchScriptStore` | take `Option<&dyn CachedLaunchScripts>`; `store.load(home)?.launch_scripts` becomes `host_scripts(home)?`, `.worktree_scripts` becomes `worktree_scripts(home)?`. Values from the api, the two constants and `repo_key_for` from the library |
| `opencode_cli_spawn.rs` (350), `opencode_cli_spawn/resume.rs` (412) | build a `LaunchScriptStore` over the session's `fs` | read a new field, `launch_scripts`, of `CliSessionStart` and `ResumedSession` |
| `cli_branch_starts.rs` (227, 348), `resume.rs` (199) | build the two structs | pass `self.launch_scripts.clone()` |
| `shim_install.rs` | the shim | the library |
| `launch_ports.rs` | - | `LaunchSessions.launch_scripts: Option<Arc<dyn CachedLaunchScripts>>` |

- **Without the port, a launch that has to read the scripts is refused by name**: "this session host was given no launch scripts", as the `Err` of
  `gate_for_launch`, which both callers already turn into `FAILED_PRECONDITION`. A local launch, and one with `legacy_connect`, reads
  nothing today and still does not ask. Taking the many-call path instead would be a fallback, and is not done.
- Host: `HostPorts.launch_scripts` in `svc_host_groups.rs` (`None` in `unwired()`), `DaemonSessionHost::with_launch_scripts(..)` beside `with_artifact_manifests`,
  passed on in `handler_state.rs`. `mount_host.rs` installs `LaunchScriptStore::new(Arc::new(tddy_fs::DiskFs))`, the form
  `host_roster_wiring.rs` uses. The store keeps nothing between calls, so two of them are what runs today.
- Unit tests of `launch_manifest.rs` (`gate_tests`): four put scripts in a store over an in-memory filesystem. They get a double that holds sets, or answers a
  `RosterError::Store`. That the store's error names the file is asserted in `tddy-host-roster/tests/host_launch_scripts_acceptance.rs`.
- Suites with a path edit, to the library: `host_launch_agent_path_acceptance`, `host_launch_worktree_overlay_acceptance` (`CODER_EXAMPLE` for
  `example_launch_script(Coder)`), `host_launch_delivery_acceptance`, `host_launch_one_call_script_acceptance`, `target_back_channel_shell_acceptance`.

Suites that start or resume on a target, and so reach the port:

| Suite (`tddy-session-lifecycle`, all `host-tools`) | Tests |
|---|---|
| `tests/derived_host_start_acceptance.rs`, `tests/orchestrator_target_start_acceptance.rs`, `tests/target_git_key_session_acceptance.rs` | 1, 3, 2 |
| `whole/worktree-tests`: `close_target_session`, `coder_target_session_acceptance`, `remote_hooks_session_acceptance`, `remote_target_session_acceptance` | 8, 8, 2, 26, and the module `remote_target_tmux_reconnect` of the last |
| `whole/wiring-tests`: `host_launch_one_call_start_acceptance` | 2 |

- Seven get `NoCachedLaunchScripts`, which answers empty sets. It goes beside `NoKnownRecipes` in `test_util`. Two places install it: the builder of
  `agent_registry_support` and the host of `remote_target_tmux_reconnect`.
- `host_launch_one_call_start_acceptance` gives the builder the real `LaunchScriptStore`: it installs a script and expects the one call.
- New tests: a start and a resume on a target, on a host with no launch scripts, are refused by name; both impls answer through their port what the inherent
  method answers.

### 5. Manifests and docs

- `BUILD.bazel` of both callers: the api and, for `tddy-agent-launch`, the library in place of the crate. `Cargo.toml` keeps a crate of which only the api is named, with a
  comment, as elsewhere. `tddy-host-roster` gets `has_api = True`.
- The new part: `Cargo.toml`, `BUILD.bazel`, README, root `Cargo.toml` and the two lists in root `BUILD.bazel`, `crates.json`.
- `bazel/acceptance/*.txt`: the label of `host_tools_acceptance`, in seven lists. README of `tddy-host-roster`.
- For `/green`: `//tools/flat-dependencies:all`; the units and suites of `tddy-host-roster`, its api and part; the units of `tddy-agent-launch` and its five suites;
  `host_tools_acceptance`; the eight suites above; every test target of `tddy-daemon-rpc`, `tddy-session-lifecycle` and `tddy-daemon` built.

## Decisions

- **A library part beside the api.** The node map puts everything in an api, but an api holds no function that does the work: rendering the shim and hashing
  a script are such. They are pure, so a library fits, and tests may name it.
- **The scripts port reads whole sets.** Matching a host by its id suffix stays in `launch_manifest.rs`, where its tests are.
- **A second roster port beside `HostRosterPort`.** That one speaks the wire's types and `Status`, and has a watch. Serving the host tools
  over it would change their answers, for example `disk_needs_newer_daemon` and the error texts.
- **A refusal, not an empty default.** With a silent empty set, a host with an installed script would take the many-call path, which
  `cached_script_for_launch` rules out in its documentation.
- **One PR.** The two rows share the api. P137 is a commit of its own and comes first: if the eight suites cannot be run, P18 is restored
  and becomes 53b with nothing else to undo.
- **Self-review of the contract (2026-12-31):** commit 2 deletes two files, and `guard_test` fails on those two edges alone. Each use of `tddy_host_roster` that a grep finds in the two crates, tests
  included, has a line in steps 3 and 4. Not proven until `/green` runs it: that no ninth suite starts on a target. The list comes from a grep for
  a request or a record with a target. The three suites on `target_tab_support` only open tabs, or resume a main that
  records no target, and `ssh_config_host` is not a target.

## TODO

- [ ] Library part and api; the two implementations.
- [ ] `tddy-daemon-rpc` and the moved suite (P137), a commit.
- [ ] Rebase onto `master` after #1651; repeat the greps of step 4.
- [ ] Injection, `tddy-agent-launch`, doubles, refusal tests (P18), a commit.
- [ ] `lines.py`; numbers corrected here.
- [ ] Manifests, acceptance labels, docs; guard green with the two rows gone; `Rust tests with host tools` read on CI.
