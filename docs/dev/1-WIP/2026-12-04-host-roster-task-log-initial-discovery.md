# Initial Discovery: #host-roster — task-log

**Changeset**: [2026-12-04-host-roster-task-log.md](./2026-12-04-host-roster-task-log.md)
**Date**: 2026-12-04
**Passes**: 5 (Exploration 1 = parent backlog scan; 2 hosts/Coder/VM; 3 work queue/web/activities; 4 tasks/streaming/tools)

## Combined Conclusions

**Tasks (`tddy-task`, `TaskService`).** A task is an in-memory `TaskHandle` (`TaskId` UUIDv7, free-form
`kind`, `session_id`, `TaskStatus`, 0..N `TaskChannel`s with a broadcast + 64 KiB `TerminalCapture`
ring, `CancellationToken`, pid slot, `result_json`). `TaskRegistry::spawn(body, kind, session_id,
channels)`; terminal tasks are evicted after 5 min (`TERMINAL_TASK_TTL`) or past 200 — and every
`execute_tool` call is a terminal task, so a finished host start would vanish within minutes. Nothing
is persisted. `TaskService` (`tddy-service/proto/tasks.proto`, handler
`tddy-daemon-sandbox/src/task_service.rs`) has ListTasks (no filters, no session scoping), GetTask,
WatchTask (whole-ring replay then live, no offset), CancelTask, SendInput, WatchTaskList. `TaskInfo`
has no session/host/labels. No paged read, no tail, no grep. The daemon has one shared registry
(`connection_arc.task_registry()`). Web: `tddy-workspace-web/src/tasks/*` (TasksScreen,
TaskOutputPane, TaskChannelOutput, useTaskChannelStream, useTaskListStream) over connect-rpc server
streaming; `useDaemonClientFor(Service, instanceId)` reaches other daemons over LiveKit (which ignores
`AbortSignal` on streams — known gap). Reusable: `read_window::line_window`,
`search_window::result_window` (`{truncated,total}`), `session_follow` cursor paging. No daemon-wide
runner streams a process's stdout/stderr live into a task (`tddy-actions::ProcessRuntime` reads to the
end); #1119 counts six git runners with inconsistent env — a new runner must take its environment
explicitly and is not for git.

**Hosts.** No host-provider abstraction exists. A *daemon host* is a `daemon_instance_id` (durable vs
routing form) seen on the common room and recorded in `hosts/known-hosts.json`; a *derived host*
(`DerivedHostKind::{Ssh,Coder}`, id `<parent>/ssh/<alias>` or `<parent>/coder/<account>/<owner>/<ws>`)
comes from `DerivedHostSource::list` (kind + list only), carries `usable`/`unusable_reason`, is never
persisted or probed. Per-host RPCs take `daemon_instance_id` and forward with
`PeerRouting::rpc_served_by_peer`. Capability precedent: `DaemonAdvertisement.sandboxed_codebase:
Option<…>` (absent = unsupported). **Coder**: REST in `tddy-daemon` (`HttpCoderWorkspaceSource`:
`GET /api/v2/workspaces?q=owner:me`, reads only owner/name/latest_build.status; `/users/me` probe);
CLI in `tddy-remote-shell::CoderShell` always `--disable-autostart`. Nothing reads `ttl_ms`,
`deadline`, or starts/stops/extends. Status words unverified against a real deployment
(`docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`). **Local VMs**:
`tddy-vm` `VmManager` (Define/List/Start/Stop/Status/Remove) over `QemuVm`; `StartVm` blocks until SSH
answers (≤300 s); state is in memory only — after a restart every VM reads `Defined` and a still-running
qemu can no longer be stopped (pid/monitor lost). A baked tddy-host VM appears as a KnownHost with no
link back to its VM record.

**Roster inputs.** No per-session host list anywhere. Child-session hosts: `SessionEntry
.daemon_instance_id` / `codebase_daemon_instance_id` / `target`; spawned children carry
`orchestrator_session_id`; work items carry `session_id` + `linked_sessions[].daemon_instance_id`.
`.session.yaml` is `deny_unknown_fields` with unlocked rewrites → list state belongs in its own
single-writer file (precedent `tabs.yaml`, `tddy-changeset/src/tab_roster.rs`). `worktree_disk`
(#1088) is per work item, host-local, read from the `WorktreeSizeCalculator` cache
(`tddy-daemon-rpc/src/exec_tool/work_queue_tools/worktree_disk.rs`, merged in `queue_legs.rs`); web
`tddy-workqueue-web/src/workItemWorktreeDisk.tsx` (`useWorkQueueWorktreeDisk` over
`WorktreeService.StreamWorktreeStats`), rendered in `WorkItemRow`; 25 GiB low threshold defined in
Rust and TS. Host disk also exists as `StreamHostStats.HostDiskStats` (60 s).

**Tools.** Project-home tool families: `pub const` names, `is_<family>_tool`, `<family>_tool_defs()`
via `tool_def(name, desc, schema)`, `ProjectHomePort` methods (every fake implements them),
registration in `project_home_catalogue.rs`, `read_only.rs` (`is_project_home_allowed_tool` + the
`mcp__tddy-tools__` list), `tddy-daemon-rpc/src/exec_tool/project_home.rs` `run_locally`,
`tddy-tools/src/exec_tool_admission.rs`, and `tddy-agent-launch/src/project_home_prompt.md`.
Template: `tddy-tool-engine/src/automation_tools.rs` (#1099). `ExecToolRpcHandler` does not hold the
`TaskRegistry` today.

**Activities.** Kinds are Rust-only (`SessionNotificationSource` in `tddy-daemon-kernel`, `WatchKind`
in `tddy-session-activity/src/session_watches/matcher.rs`; proto stops at 6 → Unspecified). Adding a
kind touches ~7 places (kernel source, DTO + From impls, WatchKind ALL/as_str/of_parts, streams.rs,
telegram skip arm, tool-engine `WATCH_KINDS` + CreateSessionWatch description, monitor_cli help,
automations limits, watch_wake). Template: #1089 (`codebase_connection.rs`, debounce, own-activity
exception).

**Web pane.** The Work Queue pane is `tddy-session-web/src/SessionWorkQueueTab.tsx` (queue owners
only): `PendingWaitsIndicator`, `AutomationsSection`, then `WorkQueueView`. #1099 template: pure
component + view types in `tddy-workqueue-web`, story under `tddy-storybook/src/tddy-workqueue-web/`,
pure `cy.mount` spec, a hook in `tddy-session-web`, a pane-level `mountWithRpc` spec.

**Backlog (Step 2b) verdicts.** See each node's `## Prerequisites`:
- `docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md` — during (n3, n7):
  status words and the lifecycle endpoints are unverified; tests use a recorded fake.
- `docs/dev/todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md` — during (n4 disk
  probe doubles as reachability): the probe carries its own short deadline; not fixed here.
- `docs/dev/todo/2026-09-15-rpcservice-has-no-cancellation-surface.md` — reference (n1, n2): a log
  stream left open after the web navigates away keeps its broadcast receiver; bounded by the task.
- `docs/dev/todo/2026-11-22-coder-target-stop-reads-exit-code-1.md` — unrelated (session stop, not
  workspace stop).
- `packages/tddy-task/docs/code-issues/oversized-file-terminal-capture.md`,
  `complexity-terminal-capture-feed.md` — reference (n1): the line log is a new module; it must not
  grow `terminal_capture.rs`.
- `packages/tddy-tools/docs/code-issues/oversized-file-server.md` — reference (n5, n9): new tools
  register in `exec_tool_admission.rs`, not `server.rs`.
- Draft #1119 — reference (n1): don't add another agent-less git runner; the new process runner is
  not used for git and takes its environment from its caller.

**Operator decisions (interview 2026-12-04).** Line log in tddy-task (file-backed, bounded, per-kind
retention); extend TaskService (filters, labels, WatchTask from_offset, ReadTaskOutput,
GrepTaskOutput); roster in a session-dir file, auto entries computed live from own host + spawned
children + queue-item sessions; Coder start/stop via `coder start`/`coder stop -y` as a task, state and
schedule over REST (`/extend`, `/ttl`); 30 s polling + on change (5 s while a lifecycle task runs);
tddy-vm gets its own Start/Stop node with restart-surviving state; disk = host free only (per-worktree
sizes leave the UI); one `host` watch kind with sub-types; remote disk via `df` over the remote shell
(≤ every 5 min); task tool scope = own + roster hosts + children; **any** roster entry can be removed
and a removed auto entry **never** comes back automatically (only a manual add restores it); `regex`
may be added to tddy-task and `reqwest` to tddy-host-service.

## Exploration 1: backlog cross-check (Step 2b) — 2026-12-04

**Agent**: parent Grep/Read
**Scope**: `docs/dev/todo/`, `packages/*/docs/code-issues/`

### Sequence

1. Grep `-il -E "autostop|scheduled shutdown|host roster|roster|tddy-task|task output|coder start|coder stop|worktree_disk|free disk|host lifecycle|vm start|unreachable"` over `docs/dev/todo/*.md packages/*/docs/code-issues/*.md` — find entries in the path of this work (≈70 hits, most "roster" = agent roster, unrelated).
2. Read heads of the eight candidates listed in Combined Conclusions — classify each.
3. `gh pr view 1119` — the git-runner finding the orchestrator flagged.

### Findings

Verdicts as listed above. No entry is blocking; none is claimed by another running streak.

## Exploration 2: hosts, Coder targets, VMs, liveness — 2026-12-04

**Agent**: Explore subagent
**Scope**: host/target/provider types, Coder REST + CLI, tddy-vm state, activity kinds, #1089


Repo: /Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle, branch `feat/hosts-roster-and-lifecycle`, HEAD fd2b5c133. This was a read-only pass and no files were changed. `docs/dev/1-WIP/2026-12-04-host-lifecycle-whole-work-initial-discovery.md` already exists here: it is untracked and its "Combined Conclusions" section is still "(pending)".

**Short answer:** nothing in the codebase starts, stops, bumps or schedules a Coder workspace today. The Coder transport deliberately never starts one. There is no capability-advertisement field on any host type. Local VMs already have Start, Stop and Status RPCs, but their state lives only in memory.

---

### 1. Sequence (chronological)

1. `git log --oneline -8`, `git status --short`, `ls packages`: see the branch state and the package list.
2. `grep -rn -E "message \w*Host\w*|rpc \w*Host\w*|service \w*Host" --include='*.proto'`: find the host proto messages.
3. `cat` of the WIP discovery doc and `ls docs/dev/1-WIP`: check for prior work.
4. `ls` of hosts-web, host-service, test-hosts, discovery, session-activity, vm, vm-build, demo-vm-service, sandbox-qemu, remote-shell: package layout.
5. Read `packages/tddy-service/proto/host.proto` (whole file): the HostService surface.
6. `grep` in `session.proto` for SessionTarget, CoderTarget, UnreachableSessionHost and daemon_instance_id, then read lines 180-270 and 440-680: target types and start events.
7. `ls -R packages/tddy-remote-shell` and `Cargo.toml`: transport crate layout.
8. `grep -rn -E "pub (enum|struct|trait) \w*(Target|Provider|HostKind|Transport|DerivedHost|KnownHost)\w*" --include='*.rs'`: Rust host, target and provider types.
9. Read `packages/tddy-changeset/src/session_target.rs`: the persisted SessionTarget.
10. Read `packages/tddy-host-service/src/derived_hosts.rs`: the DerivedHostSource trait.
11. Read `packages/tddy-host-service/src/coder_derived_hosts.rs` and `coder_workspaces.rs`: how Coder hosts are listed.
12. `grep` for impls of the Coder sources and for `api/v2/`: the HTTP adapters.
13. `grep -i` for `autostop|autostart|ttl|deadline|extend|coder start|coder stop|workspace build|"start"|"stop"`, filtered to coder/workspace: lifecycle touchpoints.
14. Read `packages/tddy-daemon/src/coder_workspace_source.rs`: the Coder REST client.
15. `grep` signatures and argv in remote-shell `coder.rs`, `coder/*.rs`, `lib.rs`, `contract.rs`; then read `coder.rs` lines 1-280 and 395-470, and `lib.rs` lines 1-340.
16. `grep` RemoteShellError variants in `error.rs`; read `packages/tddy-agent-launch/src/coder_target.rs` lines 1-140.
17. `grep -rln coder-start docs packages`, then read `packages/tddy-remote-shell/docs/changesets/2026-11-18-coder-start-sweep.md`.
18. `find docs` for coder-host, host-registry, remote-shell and hosts docs; read `docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`.
19. `wc` of hosts-web files plus `grep -o "client.<rpc>("`; read hosts-web `package.json`.
20. Read `HostsScreen.tsx`, `DerivedHostRows.tsx`, `DemoVmControls.tsx` and `VmsScreen.tsx`.
21. `grep` for HostsAppPage, VmsAppPage, listKnownHosts and listVms; `cat` of `VmsAppPage.tsx`, `HostsContent.tsx` and `HostsAppPage.tsx`.
22. Read `vm.proto` and `demo_vm.proto` in full.
23. `wc` of the VM crates; `cat` of `tddy-vm/src/lib.rs` and `vm.rs`.
24. `grep` and read of `tddy-vm/src/registry.rs` (lines 1-135 and 270-430).
25. Heads of `tddy_host.rs`, `service.rs` and `qemu.rs`; read service.rs lines 40-120 and 405-475 and qemu.rs lines 735-760.
26. Read the tddy-demo-vm-service sources.
27. Heads of sandbox-qemu `lib.rs` and vm-build `lib.rs`; `grep` for VmManager and VmServiceImpl wiring; read `tddy-daemon/src/runtime/mount_entries.rs` lines 275-305.
28. `ls` and `wc` of host-service; read `host_registry.rs` lines 1-200.
29. Read `tddy-daemon-kernel/src/daemon_identity.rs` and `tddy-host-service/src/multi_host.rs` lines 1-60.
30. Read `host-service/src/service/derived_host_resolution.rs` and `service/derived_hosts.rs`.
31. `grep` for shell_for_coder_target, shell_for_target and resolve_derived_host; read agent-launch `opencode_cli_spawn/session_start.rs` lines 80-150 and `remote_agent_launch/target.rs`.
32. Read the head of `tddy-session-driver/src/target.rs`, `tests/coder_live_production.rs` lines 60-100, and `tddy-daemon/src/coder_credential_source.rs` lines 1-40.
33. `ls -R` of tddy-session-activity and its README; `wc` of its src.
34. `git log origin/feat/codebase-connection-activity-events` (that ref no longer exists); `git log --grep`; history of `codebase_connection.rs`.
35. `gh pr view 1089 --json state,title,files,...`
36. Read `docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md`.
37. `grep` the API of `codebase_connection.rs`, then read lines 380-500.
38. `grep` for CodebaseConnectionWatcher wiring; read the SessionNotificationSource enum in `tddy-daemon-kernel/src/session_notification.rs`.
39. `grep` the WatchKind enum in `session_watches/matcher.rs` and the proto enum in `activity.proto` (lines 520-570).
40. Read `tddy-daemon/src/runtime/tasks.rs` lines 85-135.
41. `grep -rln -i unreachable` counted per package; `grep "did not answer"`.
42. `grep` config identity keys in `tddy-daemon-kernel/src/config.rs`; read the rest of `daemon_identity.rs`.
43. Head of `host_desktop_targets.rs`; `ls tddy-users-file`; `grep` for desktop.yaml, hosts.yaml and users.yaml.
44. Heads of `tddy-users-file` lib.rs, the tddy-test-hosts README and `tddy-discovery` lib.rs.
45. `grep` of the `tddy-accounts/src/coder_account.rs` API.
46. `grep` of session-create-web for usable; read `tddy-tool-engine/src/start_options.rs` lines 40-80.
47. `grep -i capabilit` across the host crates; read `docs/ft/web/hosts-screen.md` lines 1-60.
48. Current branch and origin/master; `grep` for not-running checks.
49. `grep` for Unreachable in coder.rs; read coder.rs lines 395-470.
50. `grep` of the host-service peer routing and builders.
51. `grep` for callers of listCoderWorkspaces and listDerivedHosts; read `tddy-client-web/src/hostDirectory/derivedSource.ts` and `types.ts`.
52. `grep` and read of `DaemonAdvertisement` in `tddy-daemon-livekit/src/livekit_peer_discovery.rs` lines 105-180.
53. `grep` for instance_id in tddy-vm; read `tddy_host.rs` lines 66-80 and `service.rs` lines 525-545.

---

### 2. Inspected files and the excerpts that mattered

### Protos
**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-service/proto/host.proto`**

`service HostService` has these RPCs:
- `ListEligibleDaemons`
- `ListKnownHosts` (the durable registry; `online` is computed per call)
- `GetHostTooling`
- `StreamHostPrompts`, `AnswerHostPrompt`
- `AddHostKey`, `ListHostKeyCandidates`
- `ListSshConfigHosts`
- `ListCoderWorkspaces` ("Asked of the deployment over HTTP, not through the `coder` CLI")
- `ListDerivedHosts` ("Listed live … never persisted: a derived host has no first-seen or last-seen, and is not probed for reachability, telemetry or tooling")
- `StreamHostStats`

Messages that matter:
- `message CoderWorkspace { owner=1; name=2; status=3 /* deployment's word, e.g. "running","stopped","starting","failed" */; bool running=4; }`. The comment on it says: "Nothing here starts a workspace."
- `message KnownHostEntry { instance_id=1; label=2; bool online=3; first_seen_unix_ms=4; last_seen_unix_ms=5; repos_base_path=6; max_attachment_bytes=7; bool is_local=8; routing_instance_id=9; }`
- `enum DerivedHostKind { UNSPECIFIED=0; SSH=1; CODER=2; }`
- `message DerivedHost { string id=1; string label=2; DerivedHostKind kind=3; string parent_instance_id=4; session.SessionTarget target=5; bool usable=6; string unusable_reason=7; }`
  - Id formats: `<parent_instance_id>/ssh/<alias>` and `<parent_instance_id>/coder/<account_id>/<owner>/<workspace>`.
  - Usability: "A Coder workspace is only [usable] while it is running and the parent daemon has the `coder` CLI. A host that is not usable is still listed."
- `HostCoderCli { bool installed=1; string version=2; }` is carried in `GetHostToolingResponse.coder_cli=6`.
- `enum ProbeOutcome { UNSPECIFIED, OK, FAILED, UNSUPPORTED }`. The OK, FAILED and UNSUPPORTED split is the house style for honest answers.

**`packages/tddy-service/proto/session.proto`**
- Lines 477-507:
  ```
  message SessionTarget { oneof kind { SshTarget ssh = 1; CoderTarget coder = 2; } }
  message SshTarget { string config_host = 1; }
  message CoderTarget { string account_id = 1; string owner = 2; string workspace = 3; string agent = 4; }
  ```
  The token is never carried; it is read from the vault at start and at every resume.
- `SessionEntry.target = 40` and `StartSessionRequest.target = 50`.
- `message UnreachableSessionHost { daemon_instance_id = 1; reason = 2; }` appears in `ListSessionsResponse.unreachable_hosts`.
- `StartRemoteCall` (`#coder-start` 8/10) has `Outcome { EXITED, TIMED_OUT, UNREACHABLE }`, plus `host` (e.g. "coder target ada/devbox"), command, duration, exit_code, stderr_tail and call_id. `StartRemoteCallActivity` carries started and stderr_line events. `StartSessionEvent`'s oneof includes `phase`, `keep_alive`, `remote_call` and `remote_call_activity`. This is where a "starting workspace…" progress event could ride.

**`packages/tddy-service/proto/vm.proto`**
- `service VmService { BuildVmImage(stream), DefineVm, ListVms, ListVmImages, StartVm, StopVm, GetVmStatus, RemoveVm, BuildTddyHostImage(stream), CreateVmFromPreparedBase }`
- `enum VmState { UNKNOWN=0; DEFINED=1; BOOTING=2; RUNNING=3; STOPPED=4; ERROR=5; }`
- `VmInfo { name, state, ssh_host_port, share_url, error_message }`
- `StartVmResponse { VmState state; message }`, `StopVmResponse { ok; message }`, `GetVmStatusResponse { state; ssh_host_port; share_url; message }`
- `TddyHostLiveKit`: the baked guest daemon announces itself on the common room.
- There is no auto-stop, TTL or deadline field anywhere.

**`packages/tddy-service/proto/demo_vm.proto`**
- `service DemoVmService { StartDemoVm, StopDemoVm, GetDemoVmStatus }`, keyed by `session_id`.
- `enum DemoVmState { UNKNOWN, BOOTING, RUNNING, STOPPED, ERROR }`

**`packages/tddy-service/proto/activity.proto`** (lines 524-540)
- The proto `SessionNotificationSource` enum only goes up to `SESSION_ENDED = 6`. Newer Rust sources, CodebaseConnection among them, map to `Unspecified` on the wire. The #1089 changeset confirms this: "DTO / proto (`Unspecified`)".

### Rust: target and host types
**`packages/tddy-changeset/src/session_target.rs`** (persisted in `.session.yaml`, re-exported as `tddy_core::SessionTarget`)
```rust
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionTarget {
    Ssh { config_host: String, #[serde(default, skip_serializing_if="is_false")] forward_agent: bool },
    Coder { account_id: String, owner: String, workspace: String,
            #[serde(default, skip_serializing_if="Option::is_none")] agent: Option<String>,
            #[serde(default, skip_serializing_if="is_false")] forward_agent: bool },
}
```
- A test refuses an unknown kind (`kind: teleport`) and a `token:` field. Any new per-target lifecycle field therefore needs `serde(default)`.

**`packages/tddy-host-service/src/derived_hosts.rs`**
- `pub fn kind_segment(kind: DerivedHostKind) -> Option<&'static str>`
- `pub fn ssh_derived_host_id(parent, alias)`
- ```rust
  #[async_trait] pub trait DerivedHostSource: Send + Sync {
      fn kind(&self) -> DerivedHostKind;
      async fn list(&self, os_user: &str) -> Result<Vec<DerivedHost>, String>;
  }
  ```
- `SshConfigDerivedHosts::new(files, parent_instance_id)`. SSH hosts are always `usable: true`.

**`packages/tddy-host-service/src/coder_derived_hosts.rs`**
- `CODER_CLI_NOT_INSTALLED` constant.
- `CoderAccountRef { account_id, label }` and the trait `CoderAccountSource::accounts_of(subject)`.
- Id helpers: `coder_derived_host_id(parent, account, owner, ws)`, `coder_account_host_id(parent, account)` (used for an account whose listing failed), `coder_host_label` → `"<ws> (<label>)"`, `workspace_not_running_reason(status)` → `"the workspace is <status>"`.
- `CoderDerivedHosts::new(parent, subject, accounts, credentials, workspaces, coder_cli)`. `workspace_host` computes `usable = is_running && coder_cli.installed`.

**`packages/tddy-host-service/src/coder_workspaces.rs`**
- `pub use tddy_remote_shell::CoderCredentials`
- `enum CoderCredentialError { VaultLocked, NoSuchAccount(String), Unavailable(String) }`
- `trait CoderCredentialSource { fn credentials_for(&self, subject, account_id) -> Result<CoderCredentials, CoderCredentialError>; }`
- `struct CoderWorkspace { owner, name, status }` with `RUNNING = "running"` and `is_running()`.
- `enum CoderWorkspaceListError { Rejected, Unreachable, Unusable }`
- ```rust
  #[async_trait] trait CoderWorkspaceSource { async fn workspaces(&self, &CoderCredentials) -> Result<Vec<CoderWorkspace>, CoderWorkspaceListError>; }
  ```
  Its doc says: "`GET /api/v2/workspaces?q=owner:me` with the token in the `Coder-Session-Token` header."
- `CoderNotWired` is the fallback when Coder is not wired.

**`packages/tddy-daemon/src/coder_workspace_source.rs`**
- `HttpCoderWorkspaceSource { client: reqwest::Client }` with `LISTING_TIMEOUT = 20s`.
- The only Coder REST read is `GET {url}/api/v2/workspaces?q=owner:me`.
- It deserializes only `workspaces[].{owner_name, name, latest_build.status}`.
- The workspace UUID, `ttl_ms`, `deadline`, `autostart_schedule` and `latest_build.transition` are not read.
- A 401 maps to `Rejected(message)`.

**`packages/tddy-daemon/src/coder_deployment_probe.rs`**
- `GET /api/v2/users/me`, used at account connect.

**`packages/tddy-daemon/src/coder_credential_source.rs`**
- `VaultCoderCredentialSource` and `VaultCoderAccountSource` sit over `tddy_accounts::CoderAccounts` and `SessionVaults`.
- At line 99 it builds `tddy_agent_launch::target_shells::SessionTargetShells::new(...)`.

**`packages/tddy-daemon/CLAUDE.md`**
- "`tddy-daemon` — wiring only … An adapter, port implementation or translation layer, however small — implement the port in the crate that defines it."
- The existing `HttpCoder*` adapters live in the daemon anyway, which contradicts this rule. A new Coder lifecycle HTTP client should therefore go into a library crate.

**`packages/tddy-accounts/src/coder_account.rs`**
- `CoderDeploymentUrl`
- `CoderAccount { account_id, label, deployment_url, username, user_id }`
- `CoderAccounts::credentials_for`
- `trait CoderDeploymentProbe`

### Rust: Coder transport and start path
**`packages/tddy-remote-shell/src/coder.rs`**
- Module doc: "`coder ssh` is run with `--disable-autostart` always: this transport never starts a workspace. One that is not running is `RemoteShellError::Unreachable`, with what the CLI said."
- `CoderCredentials { url, token: SecretString }` and `CoderWorkspaceRef { owner, name, agent: Option<String> }`. Display is `owner/name[.agent]`.
- `CoderShell { coder: PathBuf, ssh: PathBuf, credentials, workspace, forwarding }` with `TRANSPORT = "coder"`, `URL_VARIABLE = "CODER_URL"` and `SESSION_TOKEN_VARIABLE = "CODER_SESSION_TOKEN"`.
- One-shot: `fn command()` runs `coder ssh --disable-autostart [--forward-agent] <ws> -- sh -c '<cmd>'`.
- Streamed: `fn proxy_command()` builds `coder ssh --stdio --disable-autostart <ws>`, used as the OpenSSH ProxyCommand.
- `interactive()` (lines 513-526) also uses `ssh --disable-autostart`.
- `exec()` doc: "A `coder` that exits non-zero without having run the command — a workspace that is stopped, an agent that is not connected, a token the deployment refuses — is `RemoteShellError::Unreachable`."

**`packages/tddy-remote-shell/src/lib.rs`**
- `ShellAddress { transport: String, name: String }`, displayed as `"<transport> target <name>"`.
- ```rust
  trait RemoteShell { fn address(); fn agent_forwarding(); async fn exec(ExecRequest); async fn exec_observed(); async fn exec_streamed(&str); fn interactive(&str) -> InteractiveCommand; read_file; write_file }
  ```
- Exports `CoderShell`, `SshShell`, `LocalShell`, `PinnedAgentShell`, `RecordedShell` (which emits `RemoteCallReport`) and `InMemoryShell` behind the test-support feature.

**`packages/tddy-remote-shell/src/error.rs`**
- `enum RemoteShellError { Unreachable{..}, TimedOut{..}, Exited{status, stderr}, Spawn(String) }`

**`packages/tddy-agent-launch/src/coder_target.rs`**
- `enum CoderTargetError { NotACoderTarget, NoWorkspace, VaultLocked, NoSuchAccount, Unavailable }`
- `pub fn shell_for_coder_target(target: &SessionTarget, subject: &str, credentials: &dyn CoderCredentialSource) -> Result<Arc<dyn RemoteShell>, CoderTargetError>`
- `shell_for_coder_target_through(coder_binary, ssh_binary, …)`
- `NoCoderAccounts`

**`packages/tddy-agent-launch/src/opencode_cli_spawn/session_start.rs`** (lines 97-130)
- `pub(crate) fn shell_for_session_target(target, subject, credentials) -> Result<Arc<dyn RemoteShell>, Status>`
- An SSH target goes through `shell_for_target`; a Coder target goes through `shell_for_coder_target`.
- VaultLocked or Unavailable maps to `failed_precondition`; anything else maps to `invalid_argument`.
- The result is wrapped in `PinnedAgentShell` unless the agent is forwarded.
- There is no check of the workspace's running state before launch, and no start.

**`packages/tddy-agent-launch/src/remote_agent_launch/target.rs`**
- `enum TargetError { NoSshHost, Unsupported(String) }`
- `pub fn shell_for_target(&SessionTarget)` handles SSH only.
- `session_target_of_proto` and `proto_of_session_target`.

**`packages/tddy-host-service/src/service/derived_host_resolution.rs`**
- ```rust
  pub async fn resolve_derived_host(&self, session_token: &str, id: &str) -> Result<ResolvedDerivedHost, DerivedHostResolutionError>
  ```
  This is the orchestrator start path.
- `DerivedHostResolutionError::{Unauthenticated, Listing, Unknown{id,listed}, Unusable{id,reason}}`. A stopped workspace is refused here as `Unusable`.
- Caller: `packages/tddy-daemon-rpc/src/exec_tool/project_home/port.rs:136`.

**`packages/tddy-host-service/src/service/derived_hosts.rs`**
- `list_derived_hosts_impl` first routes through `rpc_served_by_peer("ListDerivedHosts", …)`.
- It then resolves github_user to os_user.
- Sources: SSH config, then extra sources from `with_derived_host_source`, then `coder_derived_hosts(&github_user, coder_cli)`, where coder_cli comes from `cached_tooling`.
- The first failure gives `FAILED`, and the hosts that did list are kept.

**`packages/tddy-session-driver/src/target.rs`**
- `enum DriverTarget { Local, Ssh{alias}, Coder{workspace: CoderWorkspaceRef} }`, parsed from `coder:<owner>/<ws>[.<agent>]`.

**`packages/tddy-session-driver/tests/coder_live_production.rs`**
- Uses the real CLI: `coder ssh --disable-autostart <addr> -- <script>`.

**`packages/tddy-tool-engine/src/start_options.rs`**
- `DerivedHostChoice { id, label, kind: "ssh"|"coder", parent_daemon_instance_id, usable, unusable_reason }`

### Rust: host registry and identity
**`packages/tddy-host-service/src/host_registry.rs`**
- The file is `<tddy_data_dir>/hosts/known-hosts.json`.
- Entries are never removed. `MAX_KNOWN_HOSTS = 512`; `LAST_SEEN_REFRESH_FLOOR_MS = 1h`.
- `KnownHost { instance_id /* durable */, label, first_seen_unix_ms, last_seen_unix_ms, repos_base_path, max_attachment_bytes }`
- `KnownHostView { host, online, is_local }`
- `HostSighting`
- `trait HostRegistry { record_snapshot(seen, departed, now); record_sighting; record_departure; known_hosts(live_roster) }`
- Doc: "Liveness is deliberately *not* stored."

**`packages/tddy-daemon-kernel/src/daemon_identity.rs`**
- **Durable** id: `local_base_instance_id_for_config(config)` returns `config.daemon_instance_id` or the short hostname (or "local").
- **Routing** id: `local_instance_id_for_config(config)` returns the durable id, plus `-<startup_ms>` when `daemon_instance_id_append_startup_timestamp`.
- Config keys: `daemon_instance_id: Option<String>` and `daemon_instance_id_append_startup_timestamp: bool` (`config.rs:163-168`), plus `livekit.common_room` (`config.rs:461`).

**`packages/tddy-host-service/src/multi_host.rs`**
- `DaemonInstanceId(pub String)`
- `EligibleDaemonInfo { instance_id, label }`
- `trait EligibleDaemonSource { list_eligible_daemons(); live_known_hosts(); routing_instance_id_of(durable); peer_project_entries() }`

**`packages/tddy-host-service/src/peer_routing.rs`**
- `PeerRouting::{classify_daemon_route, classify_addressed_daemon_route, rpc_served_by_peer, stream_served_by_peer}`. This is the pattern every per-host RPC addressed by `daemon_instance_id` uses.

**`packages/tddy-host-service/src/service/builders.rs`**
- `HostServiceImpl::with_*` builders: `eligible_daemon_source`, `common_room`, `host_registry`, `host_tooling`, `coder_credentials` (175), `coder_workspaces` (185), `derived_host_source` (195), `coder_accounts` (206), and others.

**`packages/tddy-daemon-livekit/src/livekit_peer_discovery.rs`** (lines 110-179)
- `DaemonAdvertisement { instance_id, label, repos_base_path, max_attachment_bytes, sandboxed_codebase: Option<SandboxedCodebaseSupport>, signing_key_id, signing_public_key }`
- `sandboxed_codebase` is the only existing **capability advertisement** precedent. `None` is left off the wire and means "does not serve", and the same function feeds `/api/config`.

**`packages/tddy-host-service/src/host_desktop_targets.rs`**
- `HostDesktopTarget { target_id, label, host, port, protocol, username, display?, device? }`, stored by `FileHostDesktopTargetStore`. These are desktops scoped to a host.

### Web
**`packages/tddy-hosts-web/src/HostsContent.tsx`**
- Makes one `HostService.listKnownHosts({sessionToken})` call per visit via `useDaemonClient(HostService)`; there is no stream.

**`packages/tddy-hosts-web/src/HostsScreen.tsx`**
- `HostRow { instanceId, routingInstanceId?, label, online, lastSeenUnixMs, reposBasePath, isLocal }`, sorted online first, then by label.
- Columns: Host (with a "(local)" marker), Status (Online/Offline), Last seen, Telemetry (`HostRowTelemetry`, which uses StreamHostStats), Tooling (`HostRowToolingCell`, which uses GetHostTooling and the SSH agent, SSH config and desktop sub-rows), Instance ID, Repos base path.
- `<DerivedHostRows>` sits under each row.
- There is no action column.

**`packages/tddy-hosts-web/src/DerivedHostRows.tsx`**
- Calls `useHostClient(HostService, addressId)` then `listDerivedHosts({sessionToken, daemonInstanceId})`, only while the parent is online.
- Each row shows the label, kind ("SSH"/"Coder"), status ("Available" or "Unavailable" plus `unusableReason`), empty telemetry and tooling cells, and the id.
- Test ids include `hosts-derived-row-<id>` and its `-status`, `-unusable-reason` and `-kind` suffixes, plus `hosts-row-<parent>-derived-hosts-failure`.
- There is no Start or Stop button.

**`packages/tddy-hosts-web/src/VmsScreen.tsx`**
- Props: `{rows: VmRow[], onStart, onStop, onRemove}` with `VmRow { name, state, sshHostPort, shareUrl, errorMessage }`.
- Start, Stop and Remove buttons are always rendered, whatever the state.
- The page is mounted by **`packages/tddy-web/src/components/vms/VmsAppPage.tsx`**, which uses `useDaemonClient(VmService)` for `listVms`, `listVmImages`, `buildVmImage`, `defineVm`, `startVm`, `stopVm` and `removeVm`. Errors are swallowed with `.catch(() => {})`. State labels are mapped by number in the `vmStateLabel()` switch.

**`packages/tddy-hosts-web/src/DemoVmControls.tsx`**
- Polls `getDemoVmStatus` every 3 s and calls `startDemoVm` and `stopDemoVm`.
- Shows BOOTING, RUNNING, STOPPED, UNKNOWN and ERROR states, with Launch, Stop and Retry actions.

**`packages/tddy-hosts-web/src/` (RPC calls)**
- The full set of `client.*` calls in hosts-web: `streamHostStats`, `streamHostPrompts`, `answerHostPrompt`, `addHostKey`, `listHostTargets`, `addHostTarget`, `inspectHostDesktop`, `startHostStream`, `startDemoVm`, `stopDemoVm`, `getDemoVmStatus`, plus `listKnownHosts` and `listDerivedHosts`.
- `listCoderWorkspaces` has no non-test web caller.

**`packages/tddy-client-web/src/hostDirectory/types.ts`**
- `HostDescriptor { hostId, label, sourceId, reposBasePath?, maxAttachmentBytes?, sandboxedCodebase?, parent?, target?: SessionTarget, usable?, unusableReason? }`. This is where a `lifecycle?` or capabilities field would naturally go.
- `derivedSource.ts` asks only connected parents.

**`packages/tddy-session-create-web/src/CreateSessionHostField.tsx`** (lines 53-57)
- An unusable host is a disabled `<option>` labelled `"<label> — <reason>"`.

### VMs
**`packages/tddy-vm/src/vm.rs`**
- ```rust
  trait Vm { boot(&VmConfig)->RunningVm; deploy; verify; forward; shutdown(RunningVm) }
  ```
- `RunningVm { ssh_host_port, monitor_socket, pid, login }`
- `VmError::{BootFailed, ShutdownFailed, NotFound, AlreadyExists, InvalidState, …}`

**`packages/tddy-vm/src/registry.rs`**
- ```rust
  enum VmState { Defined, Booting, Running, Stopped, Error(String) }
  struct VmHandle { state, running: Option<RunningVm> }  // in memory only
  ```
- `VmManager::{new(json), from_library(VmLibrary, Box<dyn Vm>), define, list -> Vec<(VmSpec, VmState)>, start(name), stop(name), status(name), remove(name), create_from_prepared_base}`
- `start` refuses Booting or Running, sets Booting, calls `backend.boot`, then sets Running or `Error`.
- `stop` requires Running, calls `backend.shutdown`, then sets Stopped or `Error`.
- Loading from disk always sets **Defined**, so state does not survive a daemon restart.

**`packages/tddy-vm/src/qemu.rs`**
- `QemuVm::boot` spawns a detached qemu and waits up to 300 s for the SSH port.
- `shutdown` sends `system_powerdown` over the QEMU monitor socket.

**`packages/tddy-vm/src/service.rs`**
- `VmServiceImpl::new(manager, user_resolver, task_registry)`. `authenticate()` only resolves the token; there is no ownership check.
- `start_vm` returns `RUNNING` once the start finishes, so the call blocks until SSH answers.
- `get_vm_status` always returns an empty `share_url`.
- Line 535 has a TODO: every VM baked from one base announces the same `daemon_instance_id`.

**`packages/tddy-vm/src/tddy_host.rs`**
- The cloud-init recipe makes the guest a tddy host whose daemon joins the common room. The guest therefore shows up as a KnownHost under a hostname-based id, but nothing links that KnownHost back to the VM record.

**`packages/tddy-vm/src/lib.rs`**
- `DemoVmServiceStub` returns `unimplemented` in `build_demo_vm_entry`.
- The real service is `tddy_session_lifecycle::connection_service::DemoVmServiceImpl` (from `packages/tddy-demo-vm-service`), wired at `packages/tddy-daemon/src/runtime/mount_socket.rs:55` and `packages/tddy-session-lifecycle/src/connection_service/svc_demo_vm_ports.rs:15`.

**`packages/tddy-demo-vm-service/src/*`**
- `DemoVmHandle { Booting, Running{vm, share_url}, Error(String) }` in an in-memory map keyed by session_id.
- Start reads `demo-plan.md` from the session dir and hard-codes x86_64, TCG, 512M, 1 CPU and SSH port 2222.

**`packages/tddy-daemon/src/runtime/mount_entries.rs`** (lines 275-302)
- Builds `VmLibrary::new(<data root>)` then `VmManager::from_library(lib, Box::new(QemuVm))`, and pushes `"vm.VmService"`.

**`packages/tddy-sandbox-qemu`**
- A sandbox runner that boots a guest for a jailed command (`wait_for_ready_marker`). It is not a host-lifecycle surface.

**`packages/tddy-vm-build`**
- A CLI over `tddy_vm::build_image` and cloud-init. The library root is `default_tddy_data_dir()` or `$HOME/.tddy`. It has no start or stop.

### Activity and liveness
**`packages/tddy-daemon-kernel/src/session_notification.rs`**
- `enum SessionNotificationSource { ActivityStatus, AgentToolCall, Presenter, Agent, PendingQuestion, SessionEnded, Message, TrunkCommit, WorkQueue, GithubPr, CodebaseConnection, BecameIdle, BecameActive }`
- `is_a_sessions_own()` decides which sources skip the operator surfaces.

**`packages/tddy-session-activity/src/session_watches/matcher.rs`**
- `enum WatchKind { Question, Permission, TurnFinished, WaitingForInput, AgentNotification, Ended, Message, TrunkCommit, WorkQueue, GithubPr, Activity, CodebaseConnection, BecameIdle, BecameActive }`
- `ALL: [WatchKind; 14]`, `as_str` and `parse`. For example `"codebase_connection"` is at line 87 and `"github_pr"` at line 85.

**`packages/tddy-session-activity/src/codebase_connection.rs`** (563 lines, no `todo!` left)
- `CodebaseHostSubscription { session_id, os_user, project_id, label, codebase_host }`
- `DisconnectReason { LeftTheRoom, DidNotAnswer(String) }`
- `CodebaseHostTransition { Connected{host, away_ms}, Disconnected{host, reason} }`
- `DEFAULT_DISCONNECT_DEBOUNCE_MS = 15_000`
- `codebase_connection_text()`, `codebase_connection_activity()`, `unreachable_host_activity()`, `follow_refusal_needs_recording()`, `follow_recovery_needed()`
- `CodebaseConnectionWatcher::new(bus: Arc<SessionNotificationBus>, liveness: Arc<dyn SubscriberLiveness>, debounce_ms)` with `subscribe`, `unsubscribe`, `on_peers(visible, now)`, `on_unanswered(host, failure, now)`, `on_answered(host, now)`, `settle(now)` and `watched_hosts()`. It publishes to the bus.

**Wiring of the watcher**
- `packages/tddy-daemon/src/runtime/tasks.rs:94-117`: `spawn_common_room_discovery_task(..., codebase_connections: Option<Arc<CodebaseConnectionWatcher>>)` passes it to `spawn_common_room_discovery_loop`.
- Also referenced from `tddy-daemon/src/runtime/mount.rs:46`, `tddy-daemon-livekit/src/{livekit_peer_forwarder.rs:30,45, peer_routing.rs:34, common_room_supervisor.rs:253, livekit_peer_discovery.rs:854,1173,1369}` and `tddy-session-split/src/split_ports.rs:144`.

---

### 3. Greps and globs with notable hits

- **`\.proto` Host messages:** host.proto (above); `screen_sharing.proto:27-38` (ListHostTargets, AddHostTarget, StartHostStream, StopHostStream, InspectHostDesktop); `work_queue.proto:475` UnreachableWorkQueueHost; `session.proto:250` UnreachableSessionHost; `project.proto:71` UnconfirmedHost and `:21` AddProjectToHost; `vm.proto:15` BuildTddyHostImage; `sandbox.proto:98` HostPoll; `session_files.proto` ReadHostDocument.
- **`pub (enum|struct|trait) …Target|Provider|Transport…` in `*.rs`:**
  - `tddy-changeset/src/session_target.rs:22` SessionTarget
  - `tddy-host-service/src/derived_hosts.rs:56` DerivedHostSource
  - `coder_derived_hosts.rs:126` CoderDerivedHosts
  - `host_registry.rs:106/122` KnownHost and KnownHostView
  - `service/derived_host_resolution.rs:25/34`
  - `tddy-agent-launch/src/coder_target.rs:28` CoderTargetError
  - `remote_agent_launch/target.rs:11` TargetError
  - `tab_target_shell.rs:24/32/47` TabTarget, TabTargetShell, SessionTargetShells
  - `tddy-session-driver/src/target.rs:12` DriverTarget
  - `tddy-tool-engine/src/start_options.rs:57` DerivedHostChoice
  - `tddy-testing-commons/src/remote_target.rs:72` StandInSshTarget
  - `tddy-session-lifecycle/tests/target_tab_support/*`
  - No `HostProvider` and no `TargetKind` type exists. "Provider" in this codebase means model and AI providers (`tddy-model-registry`, `tddy-accounts::ProviderAccount`), not hosts.
- **`-i autostop|autostart|ttl|deadline|extend|coder start|coder stop|workspace build`:**
  - The only Coder hits are `--disable-autostart`: `tddy-remote-shell/src/coder.rs:4,223,229,257,401,513,526`, `tests/coder_shell_acceptance.rs:39,185,233` and `tddy-session-driver/tests/coder_live_production.rs:84`.
  - The "ttl" hits are LiveKit token TTLs in `tddy-coder-cli/src/livekit_participant_host.rs` and `tddy-coder/src/participant_host.rs`.
  - The "deadline" hits are `ExecRequest.deadline` and test polling.
  - **Nothing touches Coder autostop, TTL, the deadline, extend, `coder start` or `coder stop`, or a workspace build transition.**
- **`impl Coder*Source for` and `api/v2/`:** `tddy-daemon/src/coder_workspace_source.rs:33,44` (`/api/v2/workspaces`); `coder_deployment_probe.rs:39` (`/api/v2/users/me`); `coder_credential_source.rs:41,127`; plus test doubles.
- **`coder-start` docs:**
  - `docs/dev/changesets/2026-11-18-{coder-start-sweep, coder-transport, coder-interactive-launch, coder-one-shots-cross-the-pty-intact, target-agent-start, start-visibility, session-driver-cli, target-test-kit, idle-status}.md`
  - `docs/dev/changesets/2026-11-19-coder-start-final-sweep.md`
  - Per-package copies of those changesets.
  - `packages/tddy-remote-shell/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md` and `2026-12-03-agent-forwarding-opt-in.md`
- **Host and Coder docs (find):**
  - `docs/dev/changesets/2026-11-16-remote-shell-{coder-hosts, coder-shell, coder-account, derived-hosts, derived-host-identity, orchestrator-target-start, …}.md`
  - `docs/dev/changesets/2026-09-06-host-registry.md`, `2026-11-07-hosts-package.md`
  - `docs/ft/web/hosts-screen*.md`, `hosts-package.md`
  - `docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`
  - The PRD paths cited in the code (`docs/ft/web/1-WIP/PRD-2026-11-15-remote-shell-coder-hosts.md` and similar) are **not present** under `docs/ft/web/1-WIP/`. Only `PRD-2026-10-18-host-desktops.md` is there.
- **`-i capabilit`:** only the tooling-probe docs, `remote_desktop_probe.rs`, and `useHasCapability` / `IPC_CAPABILITIES` (a transport media capability). There is no host lifecycle capability anywhere.
- **`unreachable` by package:** agent-launch 23, daemon-rpc 22, session-lifecycle 19, daemon 16, host-service 15, tool-engine 13, tools 12, session-activity 8, remote-shell 8, and others.
- **`did not answer`:** `tddy-agent-launch/src/peer_session_listing.rs:109,125`, `tddy-session-agents/src/svc_turn_end_reporter.rs:139`, `tddy-session-split/src/service_util.rs:271`.
- **`listCoderWorkspaces|listDerivedHosts` in web:** `DerivedHostRows.tsx`, `tddy-client-web/src/hostDirectory/derivedSource.ts`, and cypress tests (`CoderHostsAcceptance.cy.tsx`, `DerivedHostsAcceptance.cy.tsx`, `HostDirectoryAcceptance.cy.tsx`).
- **`desktop.yaml|users.yaml`:**
  - `tddy-desktop/src-tauri/src/config_source.rs`: a release build reads `~/.tddy/desktop.yaml`; dev reads `dev.desktop.yaml` or `TDDY_DAEMON_CONFIG`.
  - `tddy-users-file`: `users.yaml` maps GitHub login to OS user.
  - There is no `hosts.yaml`.
- **`instance_id` in tddy-vm:** `tddy_host.rs:72,283,317`, `service.rs:535` (the TODO), `cloud_init.rs:1481` `vm_instance_id(vm_name)` (the cloud-init instance id, which is different).

---

### 4. Findings

### Q1. What a host, target and provider are
- **Host (daemon):** a tddy-daemon identified by `daemon_instance_id`.
  - It is discovered live via the LiveKit common room (`DaemonAdvertisement`, `EligibleDaemonSource`).
  - It is recorded durably in `<tddy_data_dir>/hosts/known-hosts.json` (`HostRegistry`, `KnownHost`).
  - It is exposed as `KnownHostEntry` by `ListKnownHosts`; `online` is roster ∩ registry, computed per call.
- **Derived host:** a machine with no daemon, reached through a remote shell from a parent daemon.
  - Kinds: `DerivedHostKind::{Ssh, Coder}`.
  - Produced by the `DerivedHostSource` implementations `SshConfigDerivedHosts` and `CoderDerivedHosts`, plus extra sources via `with_derived_host_source`.
  - It is never persisted and never probed. It carries `usable` and `unusable_reason`.
  - **`DerivedHostSource` is the nearest thing to a per-provider "host provider" abstraction.** Its trait has only `kind()` and `list()`; there are no lifecycle methods.
- **Target:** the `SessionTarget` oneof (`SshTarget{config_host}` or `CoderTarget{account_id, owner, workspace, agent}`).
  - In Rust it is the `tddy_core::SessionTarget` enum, persisted in `.session.yaml` with `deny_unknown_fields`.
  - A start is addressed as `daemon_instance_id = parent` plus `target`.
- **Transport:** `RemoteShell` implementations (`SshShell`, `CoderShell`), tagged with `ShellAddress.transport` ("ssh" or "coder").
- **Provider:** there is no host-provider concept. "Provider" means model and AI accounts. A Coder **account** (`tddy-accounts::CoderAccount`, held in the per-subject vault) is the per-deployment credential the Coder source uses.
- **The Hosts screen** calls `ListKnownHosts`, `GetHostTooling`, `StreamHostStats`, `ListDerivedHosts`, the host prompt and key RPCs, and the desktop RPCs. It shows liveness, last seen, telemetry, tooling and derived-host availability. **It has no lifecycle actions and nothing in it shows capabilities.** VMs live on a separate VMs page (`#/vms`).

### Q2. How the daemon talks to Coder
- **Two channels:**
  1. **REST over reqwest** in `tddy-daemon`, using the `Coder-Session-Token` header:
     - `GET /api/v2/users/me` at account connect
     - `GET /api/v2/workspaces?q=owner:me` for listing; only owner_name, name and latest_build.status are read
  2. **The `coder` CLI** in `tddy-remote-shell::CoderShell`: `coder ssh --disable-autostart …` (one-shot via `sh -c`, interactive, and `--stdio` as an OpenSSH ProxyCommand). `CODER_URL` and `CODER_SESSION_TOKEN` are set on the child only.
- **Resolution:** a workspace is resolved either from the derived-host listing (`CoderDerivedHosts`, `resolve_derived_host`, which refuses `Unusable` when the workspace is not running) or straight from the target via `shell_for_coder_target`, with credentials from the vault at start and at every resume.
- **Nothing starts a workspace.** `--disable-autostart` is always passed, and a stopped workspace surfaces as `RemoteShellError::Unreachable` or `StartRemoteCall.OUTCOME_UNREACHABLE`.
- **Gaps to close for lifecycle:**
  - No workspace UUID, `ttl_ms`, `deadline`, `autostart_schedule` or `latest_build.transition` is read.
  - No `POST /api/v2/workspaces/{id}/builds` with a `transition` field, no `PUT …/ttl`, no `PUT …/extend`, no `coder start` / `coder stop`.
  - A new Coder lifecycle port fits next to `CoderWorkspaceSource` in `tddy-host-service::coder_workspaces`. Per `tddy-daemon/CLAUDE.md` its HTTP implementation should not go in `tddy-daemon`, even though today's two Coder HTTP adapters live there.
- Status words have not been checked against a real deployment; see `docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`.

### Q3. How local VMs are started, stopped and reported
- **The VMs page (`vm.VmService`, served by `tddy-vm::VmServiceImpl` over `VmManager::from_library(QemuVm)`):**
  - `StartVm` blocks until SSH answers (up to 300 s), and qemu runs detached.
  - `StopVm` sends `system_powerdown` over the monitor socket; it does not wait for qemu to exit.
  - `GetVmStatus` and `ListVms` report the `VmState` enum: DEFINED, BOOTING, RUNNING, STOPPED, ERROR.
  - **State is held only in memory.** After a daemon restart every VM reads `Defined`, even if qemu is still running, and the `RunningVm` handle (pid and monitor socket) is lost, so it cannot be stopped.
  - There is no ownership check beyond the token, no stream or watch of state changes, and no auto-stop.
- **Demo VMs (`demo_vm.DemoVmService`, in `tddy-demo-vm-service`):** one VM per session, kept in an in-memory map. The web polls it every 3 s.
- **`tddy-vm-build` and `tddy-sandbox-qemu`** are build and jail tools with no lifecycle API.
- **"tddy host" VMs:** a baked tddy-host VM's guest daemon joins the common room, so it appears as a KnownHost. Nothing links that KnownHost to the VM record, and every VM from one base announces the same id (TODO at `service.rs:535`).

### Q4. Host liveness, activity events and PR #1089
- **Daemon liveness** comes only from the common-room roster (`CommonRoomPeerRegistry`, 500 ms discovery tick) intersected with the registry.
- **Derived hosts get no liveness probe.** A Coder workspace's `usable` flag comes from the REST status at listing time.
- **Cross-host listings** report unreachable peers as `UnreachableSessionHost` and `UnreachableWorkQueueHost`.
- **Activity events:**
  - The kinds are the `SessionNotificationSource` enum in `tddy-daemon-kernel`, mirrored by `WatchKind` (14 kinds, string forms such as `codebase_connection`).
  - They are published on `SessionNotificationBus` and recorded in the project notification log (`project_notification_log/relayed.rs`, DTO in `storage/dto.rs`).
  - They are matched by watches (`session_watches/{matcher, store, stream, waits}.rs`; `WaitSessionWatchEvents`) and wake idle agents via `watch_wake`.
  - The proto enum has not caught up past `SESSION_ENDED = 6`, so newer sources go out as `UNSPECIFIED`.
- **PR #1089** ("feat(activity): split-repo session's codebase host emits disconnected/connected activity (n27, plan + red)") is **MERGED** (2026-12-02, commit 5d3f4512e, head branch `feat/codebase-connection-activity-events`; the remote branch has been deleted). It adds:
  - `SessionNotificationSource::CodebaseConnection` and `WatchKind::CodebaseConnection` (`"codebase_connection"`).
  - `tddy_session_activity::codebase_connection` (now fully implemented) with the text forms "codebase host <id> connected", "connected again after …" and "disconnected: left the common room / did not answer: <failure>".
  - A 15 s debounce, a not-session-own rule, an own-activity exception in the matcher, and guidance in `agent_notify_guidance.md`.
  - Wiring through livekit_peer_discovery, livekit_peer_forwarder, peer_routing, common_room_supervisor, daemon runtime mount/tasks, and split start/resume.
  - Partial success for `follow_elsewhere` with an unreachable-host record.
  - Tests: `tddy-session-activity/tests/codebase_connection_acceptance.rs`, `follow_unreachable_record.rs`, `tddy-daemon-rpc/tests/watch_follow_unreachable_host_acceptance.rs`.
  - Its changeset's open question 2 explicitly defers SSH and Coder targets, whose "host" is not a daemon peer, to "a different detector feeding the same on_unanswered/on_answered". That is the obvious hook for "workspace stopped" or "auto-stop due" events.

### Q5. Where host records are configured, id formats, daemon_instance_id
- **There is no `~/.tddy/hosts` file of host definitions.**
  - SSH targets are the explicit `Host` aliases in the OS user's `~/.ssh/config`, read live.
  - Coder hosts come from Coder accounts in the subject's credential vault (`tddy-accounts`), and their workspaces from REST.
  - Daemons are self-advertised and recorded in `<tddy_data_dir>/hosts/known-hosts.json`.
  - Host desktops are kept by `FileHostDesktopTargetStore`.
  - VMs are kept in the VM & Image Library under the data root (`vm/<name>/manifest.yaml`, images in `images/01-base` and `images/02-prepared-base`).
- **Config files:**
  - `users.yaml` maps GitHub login to OS user (`tddy-users-file`).
  - `desktop.yaml` is the desktop app's daemon config (`~/.tddy/desktop.yaml` for release, `dev.desktop.yaml` for dev).
  - The daemon config (e.g. `/etc/tddy/daemon.yaml` in the VM guest) carries `daemon_instance_id`, `daemon_instance_id_append_startup_timestamp` and `livekit.common_room`.
- **Id formats:**
  - Daemon: `daemon_instance_id`, either configured or the short hostname. The routing form may be `<id>-<startup_ms>`, and the common-room identity is `daemon-{instance_id}`.
  - Derived SSH host: `<parent_routing_id>/ssh/<alias>`.
  - Coder workspace: `<parent>/coder/<account_id>/<owner>/<workspace>`; a failed account is `<parent>/coder/<account_id>`.
  - Coder `account_id` looks like `coder-3f1c9a52@coder.example.com`.
  - The CLI form of a workspace is `owner/workspace[.agent]`.
- **`daemon_instance_id`** means two things:
  - **Durable:** `local_base_instance_id_for_config`, used to key the registry.
  - **Routing:** `local_instance_id_for_config`, used for LiveKit identity and per-host RPC addressing. `KnownHostEntry.routing_instance_id` carries the routing form for online hosts.
  - Every per-host RPC takes `daemon_instance_id`, where empty means the daemon serving the call, and is forwarded with `PeerRouting::rpc_served_by_peer`.

### Where lifecycle could attach (precedents found)
- **Capability advertisement:** the precedent is `DaemonAdvertisement.sandboxed_codebase: Option<…>` (absent means unsupported, and the same value feeds `/api/config`) together with `HostDescriptor.sandboxedCodebase?` on the web side. `DerivedHost` has no capability field; it only has `usable` and `unusable_reason`.
- **New RPCs:** the per-host pattern `HostService.<Rpc>{session_token, daemon_instance_id, …}` with `rpc_served_by_peer` and the `ProbeOutcome` honesty style.
- **Start progress:** `StartSessionEvent` already carries `phase`, `keep_alive` and `remote_call` events, which could cover "starting workspace…".
- **Events:** the `SessionNotificationSource`/`WatchKind` pair plus a `CodebaseConnectionWatcher`-style detector.
- **Web UI:** `DerivedHostRows` (the Coder rows) and `VmsScreen` (which already has Start and Stop buttons).


## Exploration 3: work queue, worktree disk (#1088), sessions, tools, web pane, activities — 2026-12-04

**Agent**: Explore subagent
**Scope**: worktree_disk, WorkItem model, session record, tool declaration + gating, tddy-workqueue-web, activity kinds


Repo: `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle`, branch `feat/hosts-roster-and-lifecycle`, HEAD `fd2b5c133` (#1099). The tree is clean except for one untracked file, `docs/dev/1-WIP/2026-12-04-host-lifecycle-whole-work-initial-discovery.md`. It is a 7-line stub whose "Combined Conclusions" section is still "pending".

Three things you assumed in the brief are wrong:
- **The WorkItem model is not in `tddy-work-queue`.** It is in `tddy-changeset`.
- **The Automations section is not mounted by `WorkQueueView`.** It is mounted by `SessionWorkQueueTab` in `tddy-session-web`.
- **Nothing schedules a host shutdown or runs a host lifecycle task today.** A grep for `shutdown_at|scheduled_shutdown|ScheduledShutdown|auto_stop_at|idle_shutdown` finds only two daemon tests.

---

### 1. Sequence (chronological)

1. `git log -5`, `ls packages/`, `gh pr view 1088 --json title,state,files,headRefName`: repo state, package list, #1088 file list.
2. grep `worktree_disk|WorktreeDisk|worktreeDisk` (first attempt failed on a zsh glob; re-run with quoted includes) over `packages docs`, excluding `/gen/`: find where it is computed and rendered.
3. Read `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/worktree_disk.rs`: the compute function.
4. Read `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/queue_legs.rs`: where `worktree_disk` is merged into `work_queue_status`.
5. Read `packages/tddy-workqueue-web/src/workItemWorktreeDisk.tsx`: web hook and component.
6. Read `docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`: #1088 summary.
7. `wc` plus a read of `packages/tddy-worktree-service/src/filesystem_space.rs`; grep `worktree_sizes.rs` for fns, fields and concurrency: how and when it is measured.
8. `ls tddy-service/proto`; grep `worktree.proto` for `WorktreeRow`, rpcs and `StreamWorktreeStatsRequest`: the proto carrier.
9. grep `\.enqueue(` across packages; read `worktree_sizes.rs` 100-160 and `worktree.proto` 225-240: what triggers a measurement.
10. Read `service.rs` 515-545 and 635-655; grep `target_worktree_stats.rs` for `measure` and `df`: the enqueue sites and target measurement.
11. `find` over `packages/tddy-workqueue-web` plus `package.json`: package layout (it has no stories of its own).
12. Read `packages/tddy-workqueue-web/src/WorkQueueView.tsx` in full.
13. grep `*.stories.tsx` for WorkQueueView, WorkItemWorktreeDisk, AutomationsSection; `find packages/tddy-storybook`: Storybook layout.
14. `gh pr view 1099 --json files`; `ls` storybook workqueue and hosts dirs; grep `AutomationsSection` usage.
15. Read `packages/tddy-workqueue-web/src/AutomationsSection.tsx`.
16. Read `packages/tddy-session-web/src/SessionWorkQueueTab.tsx`, `useAutomations.ts`, `cypress/component/WorkQueuePaneAutomations.cy.tsx`.
17. grep `export function mountWithRpc|anInMemoryRpcBackend|aSessionsDrawerBackend`; head of `AutomationsSectionAcceptance.cy.tsx` and `AutomationsSection.stories.tsx`.
18. grep workqueue-web cypress for `anInMemoryRpcBackend|mountWithRpc`; read the head of `WorkQueueViewAcceptance.cy.tsx` and `tddy-session-web/cypress/support/rpc/inMemory.tsx`.
19. Read `tddy-workqueue-web/cypress/support/component.ts`; read `tddy-connectrpc-testkit/src/backend.ts` 280-320.
20. `ls tddy-work-queue`; grep `pub struct WorkQueue|WorkItem|LinkedSession|work-queue.yaml|WORK_QUEUE_FILE`: locate the model.
21. Read `packages/tddy-changeset/src/changeset/work_queue.rs` 1-420.
22. Read `tddy-changeset/src/session_work_queue.rs` 1-120 and `work_queue_store.rs` 60-120: persistence.
23. grep `work_queue.proto` for service, rpcs, `WorkQueueAddress`, Snapshot, Status.
24. grep `impl.*WorkQueueService.* for|WorkQueueServiceServer::new|fn watch_work_queue`; `ls tddy-work-queue/src/rpc` and `tddy-daemon-rpc/src/work_queue`.
25. Read `tddy-work-queue/src/rpc/service.rs` 1-60, `tddy-daemon-rpc/src/work_queue/ports.rs` 1-40, `tddy-work-queue/README.md`.
26. grep web `workQueue.ts` for the WorkItem interface; grep `daemonInstanceId` in workqueue-web src.
27. Read `resolveNodeSession.ts`; grep `daemon_instance_id|target` in `work_queue_tools/*.rs`.
28. Read `ops.rs` 280-360 (`status_answer`) and `work_queue_tools.rs` 1-80.
29. `ls tddy-tool-engine/src`; grep the "not offered to a session that is only addressed" message.
30. Read `packages/tddy-tool-engine/src/work_queue_tools.rs` in full.
31. Read `work_queue_tools/defs.rs` 1-120 and 140-169, and `work_queue_access.rs` 1-60.
32. grep `tool_def` and `TARGET_DAEMON_INSTANCE_ID` definitions; read `caller_records.rs` 90-140, `svc_list_exec_tools_wiring.rs` 220-260, `tddy-tools/src/server.rs` 340-370, `tddy-daemon-rpc/src/exec_tool/project_home.rs` 130-160, `tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` 240-300.
33. Read `project_home_catalogue.rs` 1-40, 60-215, 260-310; read `project_home_disk_refresh.rs` 1-60.
34. grep the `ListAutomations` registration sites; read `tddy-tools/src/exec_tool_admission.rs` 150-230 and `read_only.rs` 1-40 and 140-155; read the head of `work_group_tools.rs`.
35. `gh pr view 1107 --json files` and `gh pr view 1089 --json files,headRefName,state`.
36. `ls tddy-session-activity/src`, `README.md`, `codebase_connection.rs` 1-80.
37. grep `tddy-daemon-kernel/src/session_notification.rs` for enums; read 1-100 and 195-245; get the #1089 merge commit (`5d3f4512e`).
38. `git show 5d3f4512e --` on the kernel, matcher, streams, dto, watch tools and telegram files: the exact per-file edits that add a kind.
39. Read `session_watches/matcher.rs` 1-240; grep `activity.proto` for `enum SessionNotificationSource`.
40. `git log -S BecameIdle` and `git log -S "WorkQueue,"` on `session_notification.rs`; `git show --stat 4f08921ae` (#1096) and `2fb80e443` (#1009).
41. grep every file naming `codebase_connection|CodebaseConnection`; grep `monitor_cli.rs`.
42. grep `watch_wake.rs`, `project_home_watches.rs`, `automations/src/limits.rs`; read `svc_codebase_watch_wiring.rs`.
43. `ls` and READMEs of `tddy-session-store` and `tddy-session-catalog`.
44. grep every `pub const X: &str = "*.yaml|json|db|jsonl"`: the session-dir files.
45. Locate `TAB_ROSTER_FILENAME`, `SESSION_METADATA_FILENAME`, `SESSION_WATCHES_FILE`, `LSP_ROOTS_FILE`, `PATH_GRANTS_FILE`.
46. Read `tab_roster.rs` 1-80; grep the `SessionMetadata` fields (12-265).
47. Read `session_target.rs` 1-80; grep `SessionEntry` host fields in `session.proto`.
48. grep `host.proto` rpcs and messages; `ls tddy-hosts-web/src` and its cypress specs.
49. Read `host.proto` 105-135, 244-262, 409-440, 472-516; grep for shutdown scheduling.
50. `git status`, `ls docs/dev/1-WIP`, grep "roster" in WIP and todo docs; read the untracked discovery doc.
51. grep `<WorkQueueView|<SessionWorkQueueTab` mount sites; read `SessionMainPane.tsx` 280-330.
52. grep `project.proto` for `ListProjectAutomations`; read `tddy-daemon-rpc/src/project/automations.rs` 1-40 and the workqueue-web automations changeset.
53. Read `target_worktree_stats.rs` 1-30 and 155-200, and `WorkItemWorktreeDiskAcceptance.cy.tsx` 22-60.
54. grep `disk_for_project_dir`; read `WorkItemRow.tsx` 300-315; grep `worktreeStatsFormat.ts` exports.

---

### 2. Inspected files (why, and the excerpts that matter)

### #1088 worktree disk
**PR #1088**, "feat(worktrees): carry each worktree's filesystem free space beside its size". MERGED, branch `feat/worktree-free-disk-space`. Files:
- docs:
  - `docs/dev/changesets/2026-11-30-worktree-free-disk-space.md`
  - `docs/ft/coder/pr-stacking.md`
  - `docs/ft/web/session-worktree-inspector.md`
  - `docs/ft/web/worktree-disk-usage-streaming.md`
  - the per-package changesets
- proto and generated:
  - `packages/tddy-service/proto/worktree.proto`
  - `packages/tddy-client-web/src/gen/worktree_pb.ts`
  - `packages/tddy-rust-typescript-tests/gen/worktree_pb.ts`
- `packages/tddy-worktree-service`:
  - src: `filesystem_space.rs` (new), `lib.rs`, `service.rs`, `service_helpers.rs`, `target_worktree_stats.rs`, `worktree_sizes.rs`
  - tests: `filesystem_space_unit.rs`, `stream_worktree_stats_rpc.rs`, `target_worktree_stats_acceptance.rs`
  - docs: `docs/worktree-service.md`, `docs/worktrees.md`, `docs/code-issues/oversized-file-service.md`
- `packages/tddy-tool-engine`: `src/project_home_worktree_tools.rs`, `tests/worktree_entry_free_space.rs`
- `packages/tddy-daemon-rpc`: `src/exec_tool/work_queue_tools.rs` (declares `mod worktree_disk;`), `src/exec_tool/work_queue_tools/queue_legs.rs`, `src/exec_tool/work_queue_tools/worktree_disk.rs` (new)
- `packages/tddy-workqueue-web`: `src/workItemWorktreeDisk.tsx` (new), `src/WorkItemRow.tsx`, `src/WorkQueueView.tsx`, `src/index.ts`, `cypress/component/WorkItemWorktreeDiskAcceptance.cy.tsx`
- `packages/tddy-workspace-web`: `src/worktrees/SessionWorktreeTab.tsx`, `src/worktrees/worktreeStatsFormat.ts`, `cypress/component/SessionWorktreeTabFreeSpaceAcceptance.cy.tsx`

**`packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/worktree_disk.rs`** (190 lines). This is where the value is computed.
```rust
pub(super) fn worktree_disk_by_node(answer: &Value, sessions_base: &Path, project_id: &str,
    calculator: &WorktreeSizeCalculator) -> HashMap<String, Value> {
    ... let state = calculator.state(project_id, &path);
    if status != WorktreeSizeStatus::Cached { continue; }
    by_node.insert(node_id, json!({
        "disk_bytes": disk_bytes,
        "filesystem_free_bytes": state.filesystem_free_bytes.unwrap_or(0),
        "filesystem_total_bytes": state.filesystem_total_bytes.unwrap_or(0),
        "filesystem_space_low": state.filesystem_free_bytes.is_some_and(filesystem_space::free_space_is_low),
    }));
```
- `node_worktree_path` resolves the path from the node's `session_id` first, then from its `linked_sessions[].session_id`. Each id goes through `tddy_core::repo_root_for_session(unified_session_dir_path(sessions_base, id))`, which reads the child's `changeset.yaml` `repo_path`.
- A session that lives on another host, or a worktree never measured, adds no entry. It is never reported as zero.
- The file has 3 unit tests.

**`.../work_queue_tools/queue_legs.rs`**, `DaemonStackTools::status_through_inbox`. This is the `work_queue_status` leg. In order it:
1. refreshes through the GitHub inbox;
2. builds `ops::status_answer`;
3. adds `chain_health`;
4. calls `worktree_disk_by_node(...)` in `spawn_blocking`, using `Arc::clone(&self.worktree_sizes)`;
5. sets `node["worktree_disk"] = disk.clone()`.

**`.../work_queue_tools/ops.rs`**, `status_answer` (lines 297-338). Each node's JSON is `wave, binding_needs, node_id, title, branch (effective), session_id, linked_sessions[{session_id, daemon_instance_id}], pr_status, internal_status`. There is no host field for `session_id`.

**`packages/tddy-worktree-service/src/filesystem_space.rs`** (78 lines):
- `LOW_FREE_SPACE_BYTES = 25 GiB`
- `free_space_is_low(free) = free > 0 && free < LOW`
- `df_command(quoted) = "df -Pk {path}"`
- `local_filesystem_space(path)` runs `df -Pk`
- `parse_df_portable` takes the last parseable line and handles the wrapped-device form

**`.../worktree_sizes.rs`**:
- `WorktreeSizeCalculator` is lazy and semaphore-bounded; `DAEMON_SIZE_WALK_PERMITS = 2`.
- It persists sizes per project, so a fresh calculator serves `Cached` from the persisted file.
- `state()`, `subscribe()` (a broadcast per project, capacity 1024), `enqueue()` (which reuses an in-flight walk), `snapshot()`.
- `WorktreeSizeState` and `WorktreeSizeUpdate` carry `filesystem_free_bytes` and `filesystem_total_bytes` as `Option<u64>`.

**How often it is measured.** There is no periodic timer. A size and df walk is enqueued only by:
- `StreamWorktreeStats` (`service.rs:531-537`). It enqueues every row when `recalculate_all`, otherwise only rows whose status is `None`.
- `CalculateWorktreeSize` (`service.rs:646`).
- `RefreshWorktreeDiskUsage` (`tddy-daemon-rpc/src/exec_tool/project_home/port.rs:330`).

Target (SSH/Coder) worktrees are measured by `target_worktree_stats::measure_in_background`, which runs `git branch`, `git diff --numstat`, `du -sk` and `df -Pk` over the remote shell under the request timeout. A failure gives a stale row. `work_queue_status` reads only the cached state and never triggers a walk.

**`packages/tddy-service/proto/worktree.proto`**. The `WorktreeService` rpcs include `StreamWorktreeStats(StreamWorktreeStatsRequest) returns (stream WorktreeStatsEvent)` and `CalculateWorktreeSize`.
```proto
message WorktreeRow { string path=1; string branch_label=2; uint64 disk_bytes=3; ... WorktreeSizeStatus size_status=9;
  int64 size_calculated_at_unix_ms=10; uint64 filesystem_free_bytes=11; uint64 filesystem_total_bytes=12; }
message WorktreeStatsEvent { repeated WorktreeRow snapshot=1; WorktreeRow updated=2; }
message StreamWorktreeStatsRequest { string session_token=1; string project_id=2; bool recalculate_all=3; }
```
Two separate carriers exist:
- **Web:** the proto `WorktreeRow` on `StreamWorktreeStats`.
- **Agent:** `work_queue_status` tool JSON (not a proto message), with the `worktree_disk` block per node. `ListWorktrees` and `GetWorktree` `WorktreeEntry` also gained `filesystem_free_bytes`, `filesystem_total_bytes` and `filesystem_space_low` (`tddy-tool-engine/src/project_home_worktree_tools.rs`).

**`packages/tddy-workqueue-web/src/workItemWorktreeDisk.tsx`** (125 lines):
- `ItemWorktreeDisk { diskBytes, filesystemFreeBytes, filesystemTotalBytes: bigint; calculatedAtUnixMs }`
- `WorkItemWorktreeDiskContext`, a Map keyed by item id.
- `useWorkQueueWorktreeDisk(worktreeClient, sessionToken, projectId, refreshKey)`. It does `for await` over `worktreeClient.streamWorktreeStats({sessionToken, projectId, recalculateAll:false})` and folds snapshot and updated rows, keeping CACHED rows only, keyed by path.
- `WorkItemWorktreeDisk({itemId})` renders `<size> · <free> free ⚠ low`. Test id `work-item-worktree-disk-<id>`, with `data-disk-bytes`, `data-free-bytes` and `data-low`. Amber when low.
- It imports `formatDiskBytes` and `LOW_FREE_SPACE_BYTES` from `tddy-workspace-web` (`src/worktrees/worktreeStatsFormat.ts:5,8`).

**`WorkQueueView.tsx`:128-146**. `worktreeDiskByPath = useWorkQueueWorktreeDisk(worktreeClient, sessionToken, address.projectId, workQueueJson)`. The `refreshKey` is the queue JSON, so every queue change re-subscribes the stream. `worktreeDiskByItem` joins `node.sessionId` → `sessions[].repoPath` → path. Unlike the Rust side, the web does not fall back to `linkedSessions`. Lines 323-354 wrap the list in `WorkItemWorktreeDiskContext.Provider`. **`WorkItemRow.tsx:310`** renders `<WorkItemWorktreeDisk itemId={node.itemId} />` beside `WorkItemCommitCounts`.

**Cypress: `packages/tddy-workqueue-web/cypress/component/WorkItemWorktreeDiskAcceptance.cy.tsx`** (5 tests). It mounts the context provider directly with `cy.mount(<WorkItemWorktreeDiskContext.Provider value={new Map(...)}><WorkItemWorktreeDisk itemId="n2"/>...)`, with no RPC. Example assertions: "the row shows its worktree's size and the free space beside it", "free space unknown shows its size alone", "an item never measured shows nothing".

**Story:** none. No `*.stories.tsx` references `WorkItemWorktreeDisk`.

### Work queue model and persistence
**`packages/tddy-changeset/src/changeset/work_queue.rs`.** This is the model, re-exported as `tddy_core::changeset::{WorkQueue, WorkItem}`; `tddy-work-queue` holds the operations.
- `WorkQueue { version, nodes: Vec<WorkItem>, schedules: Vec<Schedule>, revision: u64 }`
- `WorkItem { node_id, title, description, branch_suggestion, branch, session_id: Option<String>, parents: Vec<String>, pr_status, child_state, internal_status, display_order, pr: Option<AssignedPr>, linked_sessions: Vec<LinkedSession>, labels, badges, needs: Vec<String>, files, group: Option<WorkItemGroup>, member_of }`
- ```rust
  pub struct LinkedSession { pub session_id: String,
      /// The daemon holding the session; empty for the queue's own host.
      #[serde(default)] pub daemon_instance_id: String }
  ```
- `read_session_stack(session_dir)` and `update_stack_atomic(dir, f)`.

**`packages/tddy-changeset/src/session_work_queue.rs`**:
- `WORK_QUEUE_FILE = "work-queue.yaml"`, at `<data>/sessions/<session_id>/work-queue.yaml`.
- `WORK_QUEUE_OP_JOURNAL_FILE = "work-queue.op.json"`.
- `SessionWorkQueueRecord { owner_session_id, project_id, created_at_unix_ms, title, queue: WorkQueue }`.
- `SessionWorkQueues::{create_for_session, read, update}` hold a record lock.
- A queue is created only at session start.

**`work_queue_store.rs`**: `WorkQueueStore::new(sessions_base)` has `read(project_id, queue_id)` and `update`.

**`packages/tddy-changeset/src/session_work_queue_files.rs`**: item files go in `work-queue-files/<node_id>/`.

**Web model, `packages/tddy-workqueue-web/src/workQueue.ts:24-61`**:
- `WorkItem { itemId, title, description, branchSuggestion, branch, sessionId, parents, prStatus, childState, childRecipe, internalStatus, displayOrder, pr, linkedSessions, labels, badges, files, group?, memberOf? }`
- `LinkedSession.daemonInstanceId` (line 98, parsed at line 173).

**RPC service: `packages/tddy-service/proto/work_queue.proto`.** `service WorkQueueService` (line 17) has:
- items: AddWorkItem, RepointWorkItem, ReorderWorkItem, PullBaseIntoBranch, QueryBranch, ResolveWorkItemBase, LinkWorkItem, Assign/UnassignWorkItemPr, Link/UnlinkWorkItemSession, SetWorkItemLabels/Badge/ClearBadge/Status, SetWorkQueueDependencies, GetWorkItemInbox/Outbox, Attach/DetachWorkItemFile
- queues: GetPrStatus, ListProjectWorkQueues, GetWorkQueue, GetWorkQueueGraph, GetWorkQueueWaves, GetWorkQueueCommitCounts
- streams: `StreamWorkQueueStatus` (stream `WorkQueueStatusView`), `WatchWorkQueue` (stream `WorkQueueSnapshot {revision, work_queue_json, summary}`)
- schedules and landing: Schedule/ScheduleWave/Unschedule/ListSchedules, PropagateWorkItem, LandWorkQueue
- `message WorkQueueAddress { project_id=1; queue_id=2 /* owning session id */; daemon_instance_id=3 /* empty = this daemon, peer = forwarded */ }`

**Implementation layers**:
- `packages/tddy-work-queue/src/rpc/service.rs:120`: `impl<H: WorkQueueHandler> WorkQueueService for WorkQueueServiceImpl<H>`.
- The handler trait is `tddy_session_lifecycle::WorkQueueHandler`, implemented by `packages/tddy-daemon-rpc/src/work_queue/ports.rs` (`WorkQueueRpcHandler`, "Family P").
- The RPC bodies are in `tddy-daemon-rpc/src/work_queue/*.rs` (`queue_watch.rs`, `status_stream.rs`, …).
- Socket mount: `tddy-daemon/src/local_socket_server.rs:229`.

**How a work item knows its session's host**:
- `WorkItem.session_id` has no host. Only `LinkedSession.daemon_instance_id` names one, and it is empty for the queue's own host.
- On the web, the host comes from the global `SessionEntry` list. `SessionEntry.daemon_instance_id` (field 8) is stamped at list time. `workItemSessions` and `hydrateWorkItems` join by session id, and `resolveNodeSession` joins `node.branch` to `SessionEntry.branch`.
- For the queue itself, `WorkQueueAddress.daemon_instance_id` is `session.daemonInstanceId` of the owner.
- On the Rust side, `worktree_disk` is local-only because the lookup reads the local sessions dir.

### Session record and per-session files
- **`packages/tddy-changeset/src/session_metadata.rs`**, `.session.yaml`, `SESSION_METADATA_FILENAME`. It is `deny_unknown_fields`, so a new key breaks older daemons. Host-related fields:
  - `codebase_daemon_instance_id`, `codebase_session_id` (split agent half)
  - `agent_daemon_instance_id`, `agent_session_id` (workspace half)
  - `ssh_config_host`
  - `target: Option<SessionTarget>`, `owner_subject`
  - `session_role` (`PROJECT_HOME_ROLE = "project-home"`, `ORCHESTRATOR_ROLE = "orchestrator"`, `is_orchestrator_role`)
  - others: `repo_path`, `pid`, `tmux_session`, `orchestration_mark`, `agent_conversations`, `display_name`, `agents` (roster), `agents_rev`
- **`packages/tddy-changeset/src/session_target.rs`**: `enum SessionTarget { Ssh{config_host, forward_agent}, Coder{account_id, owner, workspace, agent, forward_agent} }`, tagged by `kind`.
- **`session.proto` `SessionEntry`**: `daemon_instance_id=8`, `repo_path=4`, `orchestrator_session_id=21`, `work_queue_json=23`, `branch=28`, `codebase_daemon_instance_id=29`, `codebase_session_id=30`, `ssh_config_host=33`, `session_role=35`, `work_queue_id=38`, `target=40`, `owns_work_queue=44`, `holds_worktree=45`.
- **`packages/tddy-changeset/src/tab_roster.rs`**: `tabs.yaml`, `TabRoster { tabs: Vec<TabEntry>, unknown }`. It is stored beside `.session.yaml` on purpose, because `.session.yaml` is `deny_unknown_fields` and gets unlocked rewrites. It has a single writer, and unknown keys are preserved verbatim. Node kinds: `agent`, `shell`, `tmux`, `tmux-attach`, `sandbox`, `target`. **This is the existing precedent for a new list-like per-session file.**
- Other list-like per-session files:
  - `session-watches.json` (`tddy-session-activity/src/session_watches.rs:50`)
  - `lsp-roots.json` (`lsp_roots.rs:13`)
  - `path-grants.json` (`path_grants.rs:13`)
  - `work-queue.yaml` and `work-queue.op.json`, plus the `work-queue-files/` tree
  - `agent-activity.jsonl`, `tool-calls.jsonl`, `acp-transcript.jsonl`
  - `changeset.yaml` (`tddy-changeset` `Changeset`: `repo_path`, `orchestrator_session_id`, `queue_id`, …)
  - `catalog.db` (SQLite: actions and build targets, `tddy-session-catalog`)
- `tddy-session-store` holds atomic writes, session-dir naming and actions. It stores no host data.

### Orchestrator tools
**`packages/tddy-tool-engine/src/work_queue_tools.rs`**:
- Constants `PR_STACK_LIST = "work_queue_list"`, `PR_STACK_STATUS = "work_queue_status"`, `work_pr_read`, `work_pr_search`, `work_pr_comments`, `work_item_add|update|delete|set_status|adopt`; `STACK_ID = "queue_id"`; `WORK_QUEUE_TOOL_NAMES: [&str;10]`.
- `is_stack_tool(name)` is the OR over the per-family `*_TOOL_NAMES` lists: link, annotation, file, lineage, waves, commit_flow, schedule, work_group.
- `is_stack_read_tool` is `work_queue_status | work_pr_read | work_item_list_files | work_group_status`.
- `is_stack_tool_offered_to(access, name)`: Owner gets every tool; Addressed gets only the read tools.
- `WorkQueueOp` is the enum of parsed ops. `WorkQueueToolPort` has `daemon_instance_id()`, `list_stacks`, `access_to(caller, queue_id)` and `run_stack_op(scope, op)`. `execute_stack_tool` → `run`.
- The tool-level refusal at line 415:
  ```rust
  "not offered to a session that is only addressed by work queue {queue}: it may read its status and its pull requests only"
  ```

**`work_queue_tools/defs.rs`**: `stack_tool_defs()` returns `Vec<ToolDef>` built with `tool_def(NAME, "description", stack_object(json!({props}), &["required"]))`. `object()` adds the `daemon_instance_id` property and `stack_object()` adds `queue_id`. Family defs are appended with `defs.extend(crate::work_group_tools::work_group_tool_defs())` and similar. Arguments are parsed in `work_queue_tools/args.rs` (`StackToolArgs`, `work_queue_op_of`).

**`ToolDef { name, description, input_schema_json: String }`** (`catalog.rs:9`). The helper is `pub(crate) fn tool_def(name, description, schema: Value)` (`project_home_catalogue.rs:294`). `TARGET_DAEMON_INSTANCE_ID = "daemon_instance_id"` (`project_home_target_host.rs:23`).

**`work_queue_access.rs`**: `enum WorkQueueAccess { Owner, Addressed }`. `work_queue_access_of(caller, owner, queue)`: the owner gets Owner; a session matching an item's `session_id` or a `linked_sessions` entry gets Addressed. `work_queue_tools_offered_to(access)` filters the plan and git defs. The doc comment says "Access follows the queue, never a role".

**`work_queue_tools/caller_records.rs`**: `work_queue_caller_from_records`, and `with_work_tools_offered_to(catalogue, access)` replaces the work tools in a role catalogue. It is used by `tddy-session-lifecycle/src/connection_service/svc_list_exec_tools_wiring.rs` (`ListExecTools`).

**Daemon-side gate, `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs`:262-280** (`run_stack_tool`):
1. `forwarded_to_the_queues_host`, which forwards to the host named by `daemon_instance_id`;
2. `work_queue_caller_of`, which returns `permission_denied` "served only to a session that owns a work queue, or one an item of a work queue links to";
3. `!is_stack_tool_offered_to`, which returns `permission_denied("tool {tool} is not offered to a session that is only addressed by a work queue: it may read a queue's status and its pull requests only")`;
4. `served_on_target_host`, then `execute_stack_tool(&port, ...)`, then `record_call`.

The routing entry is `exec_tool/project_home.rs:141` `run_locally`, via `if is_stack_tool(..) { return self.run_stack_tool(..) }`.

**Role catalogue (project-home and orchestrator tools)**, `project_home_catalogue.rs`:
- `is_project_home_tool(name)` is a `matches!` list that includes `RefreshWorktreeDiskUsage`, `CreateAutomation`, ….
- `SessionToolRole { ProjectHome, ConversationSpawner, Ordinary }` and `session_offered_catalog_for(role, choices)`.
- `project_home_catalog_with()` chains tool_catalog (read-only filtered), project-home defs, git defs, `stack_tool_defs()`, stack git defs, message, file, base_freshness, path access and lsp.
- `project_home_tool_defs_with()` ends with `defs.extend(refresh_worktree_disk_usage_tool_def()); defs.push(notify_operator_tool_def());`.

**A project-home tool name must also be registered in**:
- `read_only.rs` `is_project_home_allowed_tool` (an OR of family predicates), plus its `mcp__tddy-tools__<Name>` list (line ~149)
- `packages/tddy-tools/src/exec_tool_admission.rs` (expected advertised names, ~150-230)
- `tddy-tools/src/server.rs:354`, which forwards stack tools via `dispatch_dynamic_tool`
- the `ProjectHomePort` trait method (`project_home_tools.rs:183`; for example `refresh_worktree_disk_usage`), with its dispatch arm at line 228. Every test fake in `tddy-tool-engine/tests/*` implements that port; `refresh_worktree_disk_usage` appears in 8 test files.

Example module: `packages/tddy-tool-engine/src/project_home_disk_refresh.rs`. It has a `pub const`, `fn ..._tool_def() -> Option<ToolDef>`, a `Deserialize` args struct, and `pub(crate) async fn handler(port, home, args) -> ToolOutcome`.

**PR #1107**, a recent work_* tools example ("work item can group gh stacks and free PRs, with a rolled-up status and work_group tools"). Code it touched:
- `tddy-tool-engine/src/{work_group_tools.rs, work_group_tools/tests.rs, work_queue_tools.rs, work_queue_tools/{args,caller_records,defs}.rs, read_only.rs, lib.rs}`
- `tddy-tool-engine/tests/{work_group_tools,work_queue_access,work_queue_tools_catalogue,work_queue_vocabulary}.rs`
- `tddy-tools/src/exec_tool_admission.rs`
- `tddy-session-lifecycle/src/connection_service/svc_list_exec_tools_wiring.rs`
- `tddy-daemon-rpc/src/exec_tool/{work_queue_tools.rs, work_queue_tools/{github,group_ops,ops}.rs}`
- `tddy-daemon-rpc/src/work_queue/lineage.rs`
- `tddy-daemon-rpc/tests/{project_home_session_tools_acceptance, stack_plan_tools_acceptance, work_group_tools_acceptance}.rs`
- `tddy-changeset/src/changeset/work_queue.rs`
- `tddy-work-queue/src/{group_rollup, item_ops/groups, item_ops/mod, item_ops/nodes, lineage, schedule, waves, inbox_reads, lib}.rs` and its tests
- `tddy-service/proto/work_queue.proto` plus gen TS
- `tddy-github/src/{stacks,pr_api,lib}.rs`
- `tddy-agent-launch/src/project_home_prompt.md`
- `docs/ft/coder/pr-stacking.md`

### Web Work Queue pane
**Mount chain**:
1. `tddy-session-web/src/SessionMainPane.tsx:298` renders `workQueuePanel={selectedSession.ownsWorkQueue ? <SessionWorkQueueTab .../> : undefined}` inside `SessionWithActivitySidebar`.
2. `tddy-session-web/src/SessionWorkQueueTab.tsx` renders, top to bottom:
   - `<PendingWaitsIndicator>`, fed by `usePendingWaits(projectHostClient)`
   - `<AutomationsSection>`, fed by `useAutomations(projectHostClient)`
   - `<WorkQueueView address={{projectId, queueId: session.sessionId, daemonInstanceId: session.daemonInstanceId}} watchClient={useHostClient(WorkQueueService, session.daemonInstanceId || selectedInstanceId)} .../>`

   The host clients come from `useHostClient(Service, instanceId)` and `useSelectedDaemon()` (`tddy-client-web`).
3. **The top of the pane, where the roster would go, is `SessionWorkQueueTab`, above `PendingWaitsIndicator` and `AutomationsSection`.** `WorkQueueView`'s own top is the "+ New planned PR" button row and the label filter.

**`WorkQueueView` data sources**:
- `useWorkQueueWatch(watchClient)` (`WatchWorkQueue`)
- `useWorkQueueCommitCounts`, `useWorkQueueWorktreeDisk(worktreeClient)`, `useQueryBranch`, `useWorkQueueMutations`, `useLandPropagate`, `useWorkItemLinksState` (`StreamWorkQueueStatus`, which also feeds chainHealth, schedules and waves), `useWorkQueueGraph`
- `hydrateWorkItems(stack.nodes, workItemSessions(sessions, metadata), createdBySessionId)`
- Props include `sessions: SessionEntry[]` (all hosts) and `worktreeClient`.

**Storybook** lives in a separate package, `packages/tddy-storybook/src/<package>/...stories.tsx`:
- `tddy-workqueue-web/{AutomationsSection,WorkItemGroupRow,WorkItemList}.stories.tsx`
- `tddy-hosts-web/HostsScreen.stories.tsx`
- `storyPlacement.test.ts` and `storiesRender.test.tsx` guard placement and rendering.
- Story pattern: `const meta: Meta<typeof AutomationsSection> = { title: "WorkQueue/AutomationsSection", component, decorators: [(Story)=> <div style={{width:420}}><Story/></div>] }`, with fixture constants.

**Cypress patterns**:
- **Pure component**, used for `AutomationsSectionAcceptance.cy.tsx` and `WorkItemWorktreeDiskAcceptance`: `cy.mount(<AutomationsSection automations={...} nowUnixMs={NOW} error={null}/>)`, with a `byTestId` helper and Given/When/Then comments.
- **RPC-backed in workqueue-web**, e.g. `WorkQueueViewAcceptance.cy.tsx`: `anInMemoryRpcBackend().onUnary(WorkQueueService.method.getWorkQueue, () => create(...output, {...}))`, then `cy.mountWithClients(<WorkQueueView workQueueClient={createClient(WorkQueueService, backend.transport())} .../>, backend)`.
  - `cy.mountWithClients` is defined in `tddy-workqueue-web/cypress/support/component.ts` as `withClients` from `tddy-client-web/testkit` plus `StartPassphraseProvider`.
  - The same file calls `registerUnaryBackedStream({unary: getWorkQueue, stream: watchWorkQueue, holdOpen: true, ...})`, so a stubbed `getWorkQueue` also answers the watch.
  - `anInMemoryRpcBackend` comes from `packages/tddy-connectrpc-testkit/src/backend.ts:293`.
- **Full pane in session-web**, `WorkQueuePaneAutomations.cy.tsx`: `aSessionsDrawerBackend([ORCHESTRATOR]).onUnary(WorkQueueService.method.getWorkQueue, ...).onUnary(ProjectService.method.listPendingWaits, ...).onUnary(ProjectService.method.listProjectAutomations, ...)`, then `mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen/>), backend)` and `sessionsDrawerPage.selectEndedSession(id)`.
  - `mountWithRpc` is in `tddy-session-web/cypress/support/rpc/inMemory.tsx`, and calls `mountRouted(component, {httpBackend: backend})`.
  - `aSessionsDrawerBackend` is in `tddy-session-web/cypress/support/rpc/vncBackend.ts:57`.
  - There are other `mountWithRpc` copies in `tddy-web` and `tddy-terminal-web`.

**PR #1099**, the automations list (branch `feature/automations/web-list`), as the example of adding a section:
- docs:
  - `docs/dev/changesets/2026-12-04-automations-web-list.md`
  - `docs/ft/daemon/automations.md`
  - `docs/ft/daemon/changelog/2026-12-04-automations-web-list.md`
  - `docs/ft/web/session-drawer.md`
- daemon side:
  - `packages/tddy-automations/src/{lib.rs, summary.rs}`, `tests/automation_summary_unit.rs`
  - `packages/tddy-service/proto/project.proto` (+51: `rpc ListProjectAutomations` at line 65; `ListProjectAutomationsRequest`, `ProjectAutomation`, `ListProjectAutomationsResponse`) and `tests/unbundle_service_split.rs`
  - `packages/tddy-client-web/src/gen/project_pb.ts`, `packages/tddy-rust-typescript-tests/gen/project_pb.ts`
  - `packages/tddy-daemon-rpc/src/{project.rs, project/automations.rs (new; "Family D", ProjectRpcHandler::list_project_automations_at_project_coordinate), project/pending_waits.rs, project/ports.rs, test_util.rs}`, `tests/project_automations_rpc_acceptance.rs`
  - `packages/tddy-projects/src/{handler.rs, lib.rs, service.rs}`
- web side:
  - `packages/tddy-session-web/src/{SessionWorkQueueTab.tsx (+20), useAutomations.ts (new; polls every 5 s with an AbortController)}`, `cypress/component/WorkQueuePaneAutomations.cy.tsx`
  - `packages/tddy-storybook/src/tddy-workqueue-web/AutomationsSection.stories.tsx`
  - `packages/tddy-workqueue-web/src/{AutomationsSection.tsx (new; pure presentational, props `{automations, nowUnixMs, error}`), index.ts (+6 exports)}`, `cypress/component/AutomationsSectionAcceptance.cy.tsx`
  - per-package `docs/changesets/2026-12-04-automations-web-list.md`

### Session activities
**`packages/tddy-daemon-kernel/src/session_notification.rs`**:
- `enum SessionNotificationKind { Activity, AttentionRequired }`
- `enum SessionNotificationSource { ActivityStatus, AgentToolCall, Presenter, Agent, PendingQuestion, SessionEnded, Message, TrunkCommit, WorkQueue, GithubPr, CodebaseConnection, BecameIdle, BecameActive }`
- `is_a_sessions_own()` is `Message|TrunkCommit|WorkQueue|GithubPr`; `reaches_the_operator()` is the complement minus BecameIdle and BecameActive.
- `struct SessionNotification { session_id, os_user, label, kind, source, text, agent, question, ended, activity_status, message, activity, at_unix_ms }`

**The proto `activity.proto:524` `enum SessionNotificationSource` stops at `SESSION_ENDED=6`.** Newer sources map to `Unspecified` in `tddy-session-activity/src/streams.rs` (`session_notification_event`). So a new kind needs **no proto change**; it is Rust-only.

**`packages/tddy-session-activity/src/session_watches/matcher.rs`**:
- `enum WatchKind` (serde snake_case) with `ALL: [WatchKind; 14]`, `as_str()` (`"codebase_connection"`, `"became_idle"`, …), `parse()`, `of(record)` and `of_parts(source, question, activity_status)`, which maps source to kind.
- `WatchFilter { session_ids, started_by_me, kinds: Vec<WatchKind>, activity: Option<ActivityFilter> }`.
- `watch_owes` checks `seq > position`, not acked, and `watch_matches`.
- `watch_matches`:
  - It excludes the owner's own session unless `own_activity` holds. `own_activity` is TrunkCommit, GithubPr or CodebaseConnection, or WorkQueue when the kind is AttentionRequired.
  - Message records match by recipient and sender.
  - Otherwise a record matches when the session is selected (by `session_ids` or `started_by_me` via `orchestrator_session_id`) and `filter.kinds` contains `WatchKind::of(record)`.

**Per-kind touch points, from the #1089 diff (`5d3f4512e`)**:
1. `tddy-daemon-kernel/src/session_notification.rs`: add the enum variant and its doc.
2. `tddy-session-activity/src/project_notification_log/storage/dto.rs`: add a `SourceDto` variant and both `From` impls.
3. `tddy-session-activity/src/session_watches/matcher.rs`: `WatchKind` variant, `ALL` size, `as_str`, `of_parts` arm, own-session rule, tests.
4. `tddy-session-activity/src/streams.rs`: map to proto `Unspecified`.
5. `tddy-telegram-control/src/telegram_session_subscriber.rs`: `=> false`.
6. `tddy-tool-engine/src/project_home_watch_tools.rs`: `WATCH_KINDS: [&str; N]` plus the `CreateSessionWatch` description text.

Later commits also touch:
- `tddy-tools/src/monitor_cli.rs:59` (kind list in its help text): #1009, #1096
- `tddy-daemon-rpc/src/exec_tool/watch_wake.rs:108` (which sources wake)
- `tddy-automations/src/limits.rs:25` (kind list)
- `tddy-session-activity/docs/session-notifications.md`

The producer is a new module that publishes on `SessionNotificationBus`, e.g. `tddy-session-activity/src/codebase_connection.rs` with `CodebaseConnectionWatcher`, `on_peers`, `on_unanswered`, `settle` and a 15 s debounce. The daemon wiring for it is `tddy-session-lifecycle/src/connection_service/svc_codebase_watch_wiring.rs` (`with_codebase_watch`, `spawn_codebase_settle` with a 1 s tick), mounted from `tddy-daemon/src/runtime/{mount.rs, mount_host.rs, mount_host/open_shared.rs, tasks.rs}`.

**PR #1089** (MERGED, branch `feat/codebase-connection-activity-events`, "split-repo session's codebase host emits disconnected/connected activity (n27, plan + red)"). Files:
- docs:
  - `docs/dev/1-WIP/2026-11-30-codebase-connection-activity-events.md`
  - `docs/ft/daemon/project-concept.md`
  - `docs/ft/daemon/remote-codebase-mode.md`
- `tddy-agent-launch`: `src/{agent_notify_guidance.md, codebase_connection_guidance_tests.rs, lib.rs, project_home_prompt.md}`
- `tddy-daemon-kernel`: `src/session_notification.rs`
- `tddy-daemon-livekit`: `src/{common_room_supervisor, livekit_peer_discovery, livekit_peer_forwarder, peer_routing}.rs`
- `tddy-daemon-rpc`:
  - src: `exec_tool/{project_home_remote, project_home_watches, watch_wake}.rs`
  - tests: `support/mod.rs`, `watch_follow_unreachable_host_acceptance.rs`
- `tddy-daemon`:
  - src: `runtime/{mount, mount_host, mount_host/open_shared, tasks}.rs`
  - tests: 5 acceptance tests
- `tddy-livekit-compat-tests`: 4 tests
- `tddy-session-activity`:
  - src: `codebase_connection.rs` (+563), `lib.rs`, `project_notification_log/relayed.rs`, `project_notification_log/storage/dto.rs`, `session_watches/matcher.rs`, `streams.rs`
  - tests: `codebase_connection_acceptance.rs`, `follow_unreachable_record.rs`
- `tddy-session-lifecycle`:
  - src: `connection_service.rs`, `connection_service/{handler_state, svc_codebase_watch_wiring (new), svc_host_builders, svc_trunk_watch_wiring, trunk_watch_wiring_unit_tests}.rs`
  - tests: `project_home_support/mod.rs`
- `tddy-session-split`: `src/{split_claude_cli_start, split_ports, svc_resume_split_wiring}.rs`, `tests/split_room_hosting_port.rs`
- `tddy-telegram-control`: `src/telegram_session_subscriber.rs`
- `tddy-tool-engine`: `src/project_home_watch_tools.rs`

Other kind-adding commits:
- `4f08921ae` (#1096, BecameIdle/BecameActive): adds `idle_transitions.rs`, `service/hook_reports.rs`, `session_notifications.rs` and tests.
- `2fb80e443` (#1009, WorkQueue): adds `work_queue_activity.rs` and `tddy-daemon-rpc/src/work_queue/move_activity.rs`.

### Hosts (context for "live host state")
**`packages/tddy-service/proto/host.proto` `HostService`**:
- rpcs: `ListEligibleDaemons`, `ListKnownHosts`, `GetHostTooling`, `StreamHostPrompts`, `AnswerHostPrompt`, `AddHostKey`, `ListHostKeyCandidates`, `ListSshConfigHosts`, `ListCoderWorkspaces`, `ListDerivedHosts`, `StreamHostStats`
- `StreamHostStats`: CPU every 5 s, disk every 60 s. Its `HostDiskStats { available_bytes, total_bytes, project_dir }` covers the daemon's default project dir only (`tddy-host-service/src/host_stats.rs:63,133`, `disk_for_project_dir`).
- `KnownHostEntry { instance_id, label, online, first/last_seen, repos_base_path, max_attachment_bytes, is_local, routing_instance_id }`.
- `DerivedHost { id ("<parent>/ssh/<alias>" | "<parent>/coder/<acct>/<owner>/<ws>"), label, kind, parent_instance_id, target: session.SessionTarget, usable, unusable_reason }`.

`packages/tddy-hosts-web/src` has `HostsScreen`, `HostsContent`, `DiskSpaceIndicator`, `HostStatsFooter`, `useHostStats`, `DerivedHostRows`, `HostRowTelemetry`, ….

---

### 3. Grep / glob log (pattern, scope, notable hits)

- **`worktree_disk|WorktreeDisk|worktreeDisk`** in `packages docs`:
  - `queue_legs.rs:61,74`, `work_queue_tools.rs:436`, `worktree_disk.rs:19`
  - `WorkQueueView.tsx:28,128,137,323`, `WorkItemRow.tsx:12,310`, `index.ts:12`
  - `RefreshWorktreeDiskUsage` hits in `tddy-tool-engine` (8 test fakes), `read_only.rs:149`, `tddy-tools/src/exec_tool_admission.rs:215`
- **`\.enqueue(`** in packages: `project_home/port.rs:330`, `worktree-service/service.rs:535,647`.
- **`*.stories.tsx`** referencing WorkQueueView, WorkItemWorktreeDisk or AutomationsSection: only `tddy-storybook/src/tddy-workqueue-web/AutomationsSection.stories.tsx`.
- **`AutomationsSection`** in non-test tsx: `tddy-workqueue-web/src/index.ts:37-41`, `tddy-session-web/src/SessionWorkQueueTab.tsx:10,103`.
- **`mountWithRpc|anInMemoryRpcBackend|aSessionsDrawerBackend`** definitions:
  - `tddy-connectrpc-testkit/src/backend.ts:293`
  - `tddy-session-web/cypress/support/rpc/inMemory.tsx:9`, `vncBackend.ts:57`, `screenSharingBackend.ts:27`
  - `tddy-web/cypress/support/rpc/{inMemory.tsx:40, vncBackend.ts:46}`
  - `tddy-terminal-web/cypress/support/rpc/inMemory.tsx:14`
- **The same patterns in workqueue-web cypress**: 11 specs, including WorkQueueViewAcceptance, WorkQueueLiveAcceptance, WorkItemGroupRowsAcceptance, WorkItemLinksAcceptance and WorkItemFilesAcceptance.
- **`pub struct WorkQueue|WorkItem|LinkedSession|work-queue.yaml|WORK_QUEUE_FILE`**: `tddy-changeset/src/changeset/work_queue.rs:17,62,192,395`, `session_work_queue.rs:25`, `work_queue_store.rs:77`, `tddy-daemon-rpc/src/work_queue/project_stacks.rs:148`.
- **`impl.*WorkQueueService.* for|WorkQueueServiceServer::new|fn watch_work_queue`**: `tddy-work-queue/src/rpc/service.rs:120,132,375`, `tddy-daemon/src/local_socket_server.rs:229`, `tddy-daemon-rpc/src/work_queue/{queue_watch.rs:17, ports.rs:112}`, `test_util/work_queue_service.rs:38`.
- **`daemonInstanceId`** in workqueue-web src: `workQueue.ts:98,173`, `WorkItemLinkControls.tsx:14-15` ("linked: X on host"), `useWorkQueueWatch.ts:80` ("host holding this work queue … is not reachable"), plus address plumbing in the hooks.
- **`daemon_instance_id|target`** in `work_queue_tools/*.rs`: `ops.rs:228,235,324`, `queue_legs.rs:334`.
- **"not offered to a session that is only addressed"**: `tddy-tool-engine/src/work_queue_tools.rs:415`, `tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs:275`.
- **`tool_def` and `TARGET_DAEMON_INSTANCE_ID` defs**: `project_home_catalogue.rs:294`, `project_home_target_host.rs:23`.
- **`work_queue_tools_offered_to|is_stack_tool(`**: `read_only.rs:28`, `work_queue_access.rs:47`, `caller_records.rs:116,127`, `tddy-tools/src/server.rs:354`, `svc_list_exec_tools_wiring.rs:238`, `project_home_remote.rs:62,86,93,224`, `project_home.rs:141`.
- **`"ListAutomations"|LIST_AUTOMATIONS`** (the registration footprint of a project-home tool): `tddy-tool-engine/{src/automation_tools.rs, src/project_home_catalogue.rs, tests/automation_tools.rs}`, `tddy-tools/src/exec_tool_admission.rs`, 3 daemon-rpc acceptance tests.
- **`codebase_connection|CodebaseConnection`** (41 files; the key ones): kernel `session_notification.rs`; session-activity `matcher.rs`, `dto.rs`, `streams.rs`, `relayed.rs`, `codebase_connection.rs`, `docs/session-notifications.md`; `tool-engine/project_home_watch_tools.rs`; daemon-rpc `watch_wake.rs:108`, `project_home_watches.rs:145-266`; `tddy-automations/src/limits.rs:25`; `telegram_session_subscriber.rs`; `svc_codebase_watch_wiring.rs`; daemon runtime mount files.
- **`git log -S BecameIdle`** gives `4f08921ae` (#1096). **`-S "WorkQueue,"`** gives `2fb80e443` (#1009).
- **Session-dir filename constants**: `.session.yaml` (`session_metadata.rs:266`), `tabs.yaml` (`tab_roster.rs:35`), `work-queue.yaml`, `work-queue.op.json`, `session-watches.json`, `lsp-roots.json`, `path-grants.json`, `catalog.db`, `agent-activity.jsonl`, `tool-calls.jsonl`, `acp-transcript.jsonl`, `pending-question.json`, `coder-config.yaml`, `provider-account.yaml`, `github-source.yaml`, `notification-relay.json`, `usage-context.json`, `sandbox-spawn.json`, `mcp.json`, `claude-settings.json`.
- **`shutdown_at|scheduled_shutdown|ScheduledShutdown|auto_stop_at|idle_shutdown`**: only `tddy-daemon/tests/{test_placement.rs, relay_e2e_acceptance.rs}`. No product concept exists.
- **`<WorkQueueView|<SessionWorkQueueTab`**: `SessionWorkQueueTab.tsx:110`, `SessionMainPane.tsx:300`.
- **"roster"** in `docs/dev/1-WIP` and `docs/dev/todo`: no hosts-roster plan exists, only the untracked stub.

---

### 4. Findings (State A)

1. **`worktree_disk` today is per item, measured on demand, and host-local.**
   - **Agent side:** `work_queue_status` adds `nodes[].worktree_disk {disk_bytes, filesystem_free_bytes, filesystem_total_bytes, filesystem_space_low}` in `worktree_disk::worktree_disk_by_node`, called from `queue_legs.rs::status_through_inbox`. It reads the shared `WorktreeSizeCalculator` cache and never triggers a walk. Only nodes whose session dir is on the queue host and whose worktree is already Cached get the block.
   - **Web side:** `useWorkQueueWorktreeDisk` subscribes to `WorktreeService.StreamWorktreeStats` (`WorktreeRow` fields 3, 11, 12) and re-subscribes on every queue JSON change. `WorkQueueView` joins by `SessionEntry.repoPath` of `node.sessionId`, and `WorkItemWorktreeDisk` renders inside each `WorkItemRow`.
   - **Measurement:** `df -Pk` beside `du`, with a 25 GiB low threshold defined once in Rust (`filesystem_space::LOW_FREE_SPACE_BYTES`) and once in TS (`tddy-workspace-web` `LOW_FREE_SPACE_BYTES`). It runs only when a stream subscribes (rows with status None, or all rows with `recalculate_all`), on `CalculateWorktreeSize`, or on `RefreshWorktreeDiskUsage`. At most 2 walks run at once, and results persist.
   - Host-level disk is separate: `StreamHostStats` `HostDiskStats` (project dir, refreshed every 60 s).
   - No Storybook story covers `WorkItemWorktreeDisk`. Its Cypress spec mounts the context directly.

2. **A work item records host only for linked sessions.** `WorkItem.session_id` has no host. `LinkedSession.daemon_instance_id` exists, and is empty for the queue's host. The queue's own host is `WorkQueueAddress.daemon_instance_id`. Child-session hosts come from `SessionEntry.daemon_instance_id` (and `codebase_daemon_instance_id` and `target` for split or target sessions), joined by session id or branch on the web. The queue is stored in `<data>/sessions/<owner_id>/work-queue.yaml` (`SessionWorkQueueRecord`) under a record lock, and there is no `hosts` field anywhere in it.

3. **A session's host-related facts live in `.session.yaml`:** `target` (Ssh or Coder), `ssh_config_host`, `codebase_daemon_instance_id`/`codebase_session_id`, `agent_daemon_instance_id`/`agent_session_id`, `session_role`. Because that file is `deny_unknown_fields` and gets unlocked rewrites, `tabs.yaml` (`tab_roster.rs`) is the precedent for list-like per-session state: a separate single-writer file that keeps unknown keys. Other per-session lists are `session-watches.json`, `lsp-roots.json`, `path-grants.json`, the work queue and its files dir, and `catalog.db`. None is a host list.

4. **Tool declaration and gating.**
   - **Pattern:** a `pub const NAME`, a `tool_def(name, description, json_schema)` returning `ToolDef{name, description, input_schema_json}`, and a family `*_tool_defs()` extended into `stack_tool_defs()` or `project_home_tool_defs_with()`. Work tools get the `queue_id` and `daemon_instance_id` schema properties through `stack_object` / `object`. Arguments become a `WorkQueueOp` variant in `args.rs`, and `WorkQueueToolPort::run_stack_op` serves it (`DaemonStackTools` in `tddy-daemon-rpc/src/exec_tool/work_queue_tools*.rs`).
   - **Work-tool gating follows the queue, not the role.** `WorkQueueAccess::{Owner, Addressed}` comes from `work_queue_access_of`; an Addressed session gets only the `is_stack_read_tool` set. The check runs twice: in tool-engine `run()` (line 415 message) and in the daemon's `run_stack_tool` (line 275, `permission_denied`). A cross-host queue is forwarded first, by `daemon_instance_id`.
   - **Project-home and orchestrator tools are role-gated:** `SessionToolRole`, `session_offered_catalog_for`, `is_project_home_allowed_tool`.
   - **A new tool name must also appear in** `read_only.rs` (the predicate and the `mcp__tddy-tools__` list), `tddy-tools/src/exec_tool_admission.rs`, the `ProjectHomePort` trait and every test fake of it, and `tddy-agent-launch/src/project_home_prompt.md`.

5. **The Work Queue pane is `SessionWorkQueueTab`**, shown only for sessions with `ownsWorkQueue`. Its top holds `PendingWaitsIndicator` and then `AutomationsSection`, both fed by `ProjectService` on the session's host through `useHostClient`. `WorkQueueView` comes after them.
   - #1099's template for a new section: a pure presentational component plus its exported view types in `tddy-workqueue-web`; a story in `tddy-storybook/src/tddy-workqueue-web/`; a pure `cy.mount` acceptance spec; a polling hook in `tddy-session-web` (5 s, AbortController, `rpcFailureText`); a pane-level `mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen/>), aSessionsDrawerBackend(...).onUnary(...))` spec; and a new proto RPC with a daemon-rpc handler and an acceptance test.

6. **Activity kinds are Rust-only.** The proto `SessionNotificationSource` stops at 6, and newer sources map to Unspecified. To add a kind:
   1. add a kernel `SessionNotificationSource` variant;
   2. add the `SourceDto` variant and both `From` impls;
   3. extend `WatchKind` (variant, `ALL`, `as_str`, `of_parts`, and the own-session rule in `watch_matches` if needed);
   4. add the `streams.rs` arm to Unspecified;
   5. add the telegram `false` arm;
   6. extend tool-engine `WATCH_KINDS` and the `CreateSessionWatch` description;
   7. update the `tddy-tools/src/monitor_cli.rs` kinds help, `tddy-automations/src/limits.rs`, and `watch_wake.rs` (if it should wake).

   The producer is a module that publishes `SessionNotification`s on `SessionNotificationBus`, wired in `tddy-session-lifecycle` (e.g. `svc_codebase_watch_wiring.rs`) and the daemon runtime mount. Watches filter by `WatchFilter.kinds` containing `WatchKind::of(record)`, selected by `session_ids` or `started_by_me`, and exclude the owner's own session except for the own-activity sources. Reference PRs: #1089 (CodebaseConnection), #1096 (BecameIdle/BecameActive), #1009 (WorkQueue).

7. **Nothing yet supports the roster's other fields.**
   - There is no per-session host list and no "scheduled shutdown" anywhere.
   - "Lifecycle task" exists only as the generic `TaskService` (`tasks.proto`, `taskClient`); nothing ties it to a host.
   - Existing host sources the roster can build on: `HostService.ListKnownHosts` (online, last-seen), `ListDerivedHosts` (SSH and Coder targets with `usable`), `StreamHostStats` (host CPU, memory and project-dir disk), and the per-worktree `WorktreeRow` free space.
   - The codebase-connection watcher already tracks per-host presence for split sessions.

## Exploration 4: tddy-task, TaskService, streaming, tool registration, process runners — 2026-12-04

**Agent**: Explore subagent
**Scope**: tddy-task crate, tasks.proto, session-start progress, web streaming, tool declaration, daemon process runners

Repo root: /Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle. All paths below are absolute.

---

### 1. Sequence (chronological)

1. `ls packages`, `find packages/tddy-task -type f`, `grep -rn "tddy-task" --include=Cargo.toml`: crate inventory and who depends on it.
2. Read `packages/tddy-task/Cargo.toml` and `src/lib.rs`, plus `wc -l` of the sources: public re-exports.
3. Read `packages/tddy-task/src/task.rs` in full: the core types.
4. Read `packages/tddy-task/src/registry.rs` lines 1-400: registry, retention, cancel.
5. Read `terminal_capture.rs` lines 1-140 and 170-460, `terminal_capture/paging.rs`, `capture_recording.rs` lines 1-80: ring buffer and offset paging.
6. `grep "pub fn|pub struct|pub const"` over tddy-task src; read the changeset `docs/changesets/2026-06-24-long-running-background-tasks.md`.
7. Read the feature doc `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/docs/ft/daemon/background-tasks.md` (lines 1-400): design, RPCs, retention, architecture.
8. Read `packages/tddy-service/proto/tasks.proto` in full. Grepped `TaskServiceImpl|impl.*TaskService for` and `TaskRegistry::new()` (excluding tests).
9. Read `packages/tddy-daemon-sandbox/src/task_service.rs` in full: the daemon's TaskService handler.
10. Grepped for TaskRegistry wiring in `tddy-daemon/src`, `tddy-daemon-kernel/src` and `tddy-daemon-rpc/src`. Read `packages/tddy-daemon/src/runtime/mount_entries.rs` lines 120-300, `mount.rs` lines 50-90 and `mount_host.rs` lines 140-175 and 385-410: where the registry comes from and where TaskService/VmService/ActionService are mounted.
11. Grepped `task_service` in `tddy-session-lifecycle/src/lib.rs`: it is `pub use tddy_daemon_sandbox::*`.
12. Grepped task spawn call sites (`registry.spawn(`, `.spawn(` lines, `create_terminal_task(`, `TaskHandle::new`, `registry.register(`), `TaskBody for` impls, and kind strings.
13. Read `packages/tddy-agent-launch/src/start_task.rs` lines 1-150 and `packages/tddy-session-lifecycle/src/connection_service/svc_close_session/close_task.rs` lines 1-200. Read `svc_close_session.rs` lines 60-120 and grepped `progress.write` (found in `close_task/steps.rs:37`).
14. Grepped protos for `rpc GetSessionStart|StreamStartSession|...` and for `session_start|SessionStart|start_id|remote.call`. Read `packages/tddy-service/proto/session.proto` lines 1-90 and 570-700.
15. Grepped Rust/TS for `GetSessionStart|CancelSessionStart|spawn_conversation_status|start_ledger` (file list).
16. Read `packages/tddy-tool-engine/src/start_ledger.rs` in full (475 lines) and `start_ledger/remote_calls.rs`.
17. Grepped producers of `RemoteCallActivity|RemoteCallSink`. Read `packages/tddy-remote-shell/src/lib.rs` lines 1-340 and `recorded.rs` lines 1-200; `child.rs` lines 1-80.
18. Read `packages/tddy-agent-launch/src/cli_session_worktree.rs` lines 300-390 and `packages/tddy-session-files/src/attachment_progress.rs` lines 100-160.
19. Grepped web TS for `streamStartSession|remoteCallActivity`. Read `packages/tddy-session-create-web/src/hooks/useSessionAttachments.ts` lines 1-60 and 340-450.
20. Grepped web for `watchTaskList|watchTask(|cancelTask(|TaskService`. Read `packages/tddy-workspace-web/src/tasks/useTaskChannelStream.ts`, `useTaskListStream.ts` and `TaskChannelOutput.tsx`.
21. Read `packages/tddy-client-web/src/ports/clients.tsx` lines 1-200; heads of `packages/tddy-livekit-rpc-web/src/transport.ts` and `packages/tddy-rpc-web/src/envelope-transport.ts`.
22. Listed `tddy-tool-engine/src` and `tddy-daemon-rpc/src/exec_tool`. Grepped work-queue tool name constants.
23. Read `packages/tddy-tool-engine/src/work_queue_tools.rs` lines 1-420 and `work_queue_tools/defs.rs` lines 1-80.
24. Read `packages/tddy-tool-engine/src/catalog.rs` in full, `project_home_tools.rs` in full and `project_home_catalogue.rs` in full.
25. Read `packages/tddy-daemon-rpc/src/exec_tool/role_guard.rs` in full.
26. Grepped call sites of `is_project_home_tool(|is_stack_tool(|is_conversation_spawner_tool(|session_offered_catalog_for(`. Read `packages/tddy-daemon-rpc/src/exec_tool/project_home.rs` lines 100-340, `project_home/caller.rs` lines 1-120 and `packages/tddy-tool-engine/src/read_only.rs` lines 1-60.
27. Grepped `spawn_conversation_status`. Read `packages/tddy-tools/src/server.rs` lines 110-135, 320-380, 760-830 and 959-990.
28. Grepped `conversation-start-status`. Read `packages/tddy-agent-launch/src/conversation_spawn_handler.rs` lines 1-140, `packages/tddy-host-service/src/host_session_service.rs` lines 220-270, and `begin_recorded_start`/`cancel_recorded_start` in `packages/tddy-agent-launch/src/conversation_start.rs`.
29. Read `packages/tddy-agent-launch/src/session_coordinate_handlers.rs` lines 330-400; grepped `fn stream_start_session`.
30. Outlined `packages/tddy-vm/src/service.rs`; read lines 169-300 and 405-572.
31. `git status`, `git log`, `ls docs/dev/1-WIP`. Read `docs/dev/1-WIP/2026-12-04-host-lifecycle-whole-work-initial-discovery.md` (7-line stub). `gh pr view 1119`. Read the PR #1119 doc with `git show origin/investigate/udoo-daemon-fetch-publickey:docs/dev/todo/2026-12-04-udoo-daemon-fetch-publickey-investigation.md` (grep for runners).
32. Counted `Command::new("git"|"coder"|"ssh")` per file across packages. Read `packages/tddy-git/src/remote.rs` lines 30-60 and `packages/tddy-worktree-service/src/worktree_sync.rs` lines 80-110. Grepped `Command::new` in `tddy-remote-shell` and `tddy-vm`.
33. Read `packages/tddy-actions/src/process_runtime.rs` lines 1-170. Listed `tddy-actions/src` and `tddy-spawn/src`, read the `tddy-spawn/src/lib.rs` head, grepped who depends on tddy-actions.
34. Read `packages/tddy-tool-engine/src/shell_tool.rs` lines 1-220, including `tool_await`.
35. Grepped `next_offset|"tail"|replay_before|RingBuffer|VecDeque<String>`. Read `packages/tddy-terminal-rpc/proto/terminal_session.proto` lines 1-60 and 120-200.
36. Read the heads of `packages/tddy-tool-engine/src/read_window.rs` and `search_window.rs`, `project_home_terminal_tools.rs` lines 80-120, `session_follow.rs` lines 200-290, and `packages/tddy-build/src/executor.rs` lines 380-420. Grepped TaskRegistry in tddy-bsp.
37. Read the head of `packages/tddy-daemon-rpc/src/exec_tool/result_frames.rs`; grepped the RPCs in `exec_tools.proto`.
38. Grepped host start/stop machinery in tddy-remote-shell, tddy-host-service and tddy-hosts-web; listed the RPCs in `packages/tddy-service/proto/host.proto`.
39. Read `packages/tddy-vm/src/qemu.rs` lines 535-585 and `packages/tddy-vm/src/build.rs` lines 1147-1200.
40. Grepped `startProgress.ts` cases, `useCreateSessionSubmit.ts` lines 135-160, and web uses of `remoteCall`.
41. Listed `tddy-client-web/src/connections`. Read `packages/tddy-web/src/app/rpc/daemonTransport.ts` lines 1-60 and 100-170.
42. Listed the functions in `packages/tddy-daemon-kernel/src/peer_calls.rs`; read lines 55-90 and 140-168.
43. Grepped `ListTasks|GetTask|WatchTask|TaskRegistry` in tddy-tool-engine and tddy-daemon-rpc. Read `packages/tddy-tool-engine/src/lib.rs` lines 195-240.
44. Read `packages/tddy-session-lifecycle/src/connection_service/svc_list_exec_tools_wiring.rs` lines 95-120 and 225-245, the head of `packages/tddy-tools-cli/tests/mcp_tool_advertisement_audit.rs`, and `packages/tddy-tools/src/exec_tool_admission.rs` lines 1-140.
45. Read `packages/tddy-tool-engine/src/automation_tools.rs` signatures and `packages/tddy-daemon-rpc/src/exec_tool/project_home/automations.rs` lines 92-117 (template for a new tool family).
46. Grepped `run_exec_tool_locally`. Read the `packages/tddy-daemon-rpc/src/exec_tool.rs` header and fields, and the `LocalExecTools` struct in `packages/tddy-session-lifecycle/src/connection_service/local_exec_tools.rs`.
47. Read the heads of `packages/tddy-spawn/src/clone_run.rs`, `git_progress.rs` and `packages/tddy-tool-engine/src/contained_shell.rs`.

---

### 2. Files opened, and the excerpts that mattered

### packages/tddy-task (the task crate)

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-task/src/lib.rs`**: what the crate exports:
```rust
pub use capture_recording::{CaptureRecording, RECORDING_INTERVAL};
pub use child_exit::{exit_channel, ChildExit, ExitReceiver, ExitSender, HolderGone};
pub use idle::IdleTimeoutTracker;
pub use registry::{TaskRegistry, TaskRegistryEvent};
pub use task::{AppliedOffset, ChannelKind, TaskBody, TaskChannel, TaskContext, TaskHandle, TaskId, TaskStatus};
pub use terminal_capture::{crop, highlighted_rows, CaptureChunk, CroppedCursor, CroppedGrid, GridCursor, GridRegion, RowStyles, ScreenSnapshot, StyleRun, TerminalCapture, TerminalColour, TextGrid};
pub use tokio_util::sync::CancellationToken;
```
- Dependencies: tddy-fs, async-trait, avt 0.18, bytes, tokio, tokio-util, uuid v7, libc. It has no tddy-rpc or tddy-service dependency (a leaf crate by design).

**`.../packages/tddy-task/src/task.rs`**: the task types.
- `pub struct TaskId(pub String)`. `TaskId::new()` returns `uuid::Uuid::now_v7().to_string()`.
- Status:
  ```rust
  pub enum TaskStatus { Pending, Running, Completed { exit_code: Option<i32> }, Failed { message: String }, Cancelled }
  pub fn is_terminal(&self) -> bool
  ```
  Transitions go `Pending → Running → terminal`. A cancel does not flip the status; the task body reports `Cancelled` itself.
- `pub enum ChannelKind { Stdout, Stderr, Combined, Pty }`
- `TaskChannel` fields: `channel_id`, `name`, `kind`, a `broadcast::Sender<Bytes>` with capacity 256, `capture: Arc<Mutex<TerminalCapture>>` (a 64 KiB ring), an optional stdin `mpsc`, and an `AppliedOffset` plus `watch` for input acks. API:
  ```rust
  pub fn new(id, name, kind) -> (Arc<Self>, Option<mpsc::UnboundedReceiver<Bytes>>)
  pub fn output_only(id, name, kind) -> Arc<Self>
  pub fn pty(id, name) -> (Arc<Self>, Option<UnboundedReceiver<Bytes>>)
  pub fn accepts_input(&self) -> bool
  pub fn subscribe(&self) -> broadcast::Receiver<Bytes>
  pub fn replay_capture(&self) -> Vec<u8>        // buffered_bytes, bounded 64 KiB
  pub fn write(&self, data: Bytes)               // append-to-capture + broadcast under one lock (sequence point)
  pub fn send_input(&self, data: Bytes) -> bool
  pub fn stdin_sender / output_broadcast / capture_arc / acknowledge_input / subscribe_acked_offset
  ```
- `TaskHandle` has public `id`, `session_id: String` ("Empty string for daemon-internal tasks"), `kind: String` (free-form, e.g. `"execute_tool:Read"`, `"vm_build"`, `"shell"`), `created_unix_ms`, `cancel: CancellationToken`, `pid_slot: Arc<Mutex<Vec<u32>>>` and `result_json: Arc<Mutex<Option<String>>>`. Its status is private (`Arc<Mutex<TaskStatus>>` plus a `watch::Sender`). Methods: `status()`, `status_watch() -> watch::Receiver<TaskStatus>`, `channels()`, `channel(id)`. `set_running`/`set_terminal` are `pub(crate)`, and `set_terminal` does nothing once the status is terminal. **There is no field for labels, metadata, a host or an end time.**
- `TaskContext` methods: `cancel_token()`, `is_cancelled()`, `register_child_pid(pid)`, `deregister_child_pid`, `pid_slot()`, `channel(id)`, `set_result(json)`, `task_id()`.
- `#[async_trait] pub trait TaskBody: Send + 'static { async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus; }`

**`.../packages/tddy-task/src/registry.rs`**: the registry.
```rust
const TERMINAL_TASK_CAP: usize = 200;
const TERMINAL_TASK_TTL: Duration = Duration::from_secs(5 * 60);
pub enum TaskRegistryEvent { Added(Arc<TaskHandle>), Updated(Arc<TaskHandle>), Removed(TaskId) }
#[derive(Clone)] pub struct TaskRegistry { tasks: Arc<RwLock<HashMap<TaskId, Arc<TaskHandle>>>>, task_events: Arc<broadcast::Sender<..>> /*cap 256*/ }
pub fn new() -> Self
pub async fn register(&self, handle: Arc<TaskHandle>)
pub async fn get(&self, id: &TaskId) -> Option<Arc<TaskHandle>>
pub async fn get_by_str(&self, id: &str) -> Option<Arc<TaskHandle>>
pub async fn remove(&self, id: &TaskId)
pub async fn list(&self) -> Vec<Arc<TaskHandle>>
pub async fn spawn<B: TaskBody>(&self, body: B, kind: impl Into<String>, session_id: impl Into<String>, channels: Vec<Arc<TaskChannel>>) -> Arc<TaskHandle>
pub async fn create_terminal_task(&self, kind, session_id, result_json: Option<String>, terminal: TaskStatus) -> TaskId
pub async fn cancel_task(&self, id: &TaskId) -> bool
pub fn subscribe_list(&self) -> broadcast::Receiver<TaskRegistryEvent>
pub async fn list_and_subscribe(&self) -> (Vec<Arc<TaskHandle>>, broadcast::Receiver<..>)
```
- `spawn` inserts the handle before the body starts. It then runs `tokio::spawn(body.run)` and `exit_monitor`, which emits `Updated` on every status change, applies `evict_over_cap` (oldest terminal tasks first, beyond 200), sleeps the 5-minute TTL, then calls `remove`.
- `cancel_task` triggers the token, then `escalation_safety_net`: if the task is still not terminal after a 5 s grace, it sends SIGTERM to `pid_slot` PIDs, waits 2 s, then sends SIGKILL. Only direct PIDs are signalled; there is no process-group kill.
- **Nothing is persisted.** Retention is in memory only and is lost on daemon restart.

**`.../packages/tddy-task/src/terminal_capture.rs`**, **`terminal_capture/paging.rs`**, **`capture_recording.rs`**: the ring buffer.
- `TerminalCapture::CAPTURE_LIMIT_BYTES = 64 * 1024`. Bytes are evicted from the front, and eviction chases an escape sequence it cut (at most 1024 bytes).
- Absolute byte offsets: `start_offset()` and `end_offset()`.
- Paging APIs:
  ```rust
  pub fn replay_last(&self, max_bytes: usize) -> CaptureChunk
  pub fn replay_before(&self, before_offset: u64, max_bytes: usize) -> CaptureChunk
  pub fn replay_from(&self, from_offset: u64, until_offset: u64, max_bytes: usize) -> CaptureChunk
  pub struct CaptureChunk { data: Vec<u8>, start_offset: u64, end_offset: u64, at_oldest: bool, at_end: bool }
  ```
- It also keeps a VT screen model (`snapshot()`, `text_grid()`), which adds overhead a plain log does not need.
- `CaptureRecording { start_offset, end_offset, data }` can be written to disk atomically (`write_atomically[_on]`, `read[_on]`, versioned `TDDYCAP\0` header) and has the same `replay_from`. `RECORDING_INTERVAL = 30s`. Today it is used for the session agent terminal's history.

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/docs/ft/daemon/background-tasks.md`**: the design doc. Key text:
- "A streamed session start (`StreamStartSession`) is registered as a task of kind `start_session`"; "The unary `StartSession` is not a task and cannot be cancelled."
- Known gap: "WatchTask on a remote task requires a streaming-forward protocol extension"; WatchTask returns `failed_precondition` for remote IDs.
- Known gap: setpgid subtree kill.
- Web: "`/tasks` page ... live-output pane consuming `WatchTask` via `for await`."

### Proto and the daemon's TaskService

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-service/proto/tasks.proto`**
```proto
service TaskService {
  rpc ListTasks (ListTasksRequest) returns (ListTasksResponse);
  rpc GetTask (GetTaskRequest) returns (GetTaskResponse);
  rpc WatchTask (WatchTaskRequest) returns (stream TaskOutputEvent);
  rpc CancelTask (CancelTaskRequest) returns (CancelTaskResponse);
  rpc SendInput (SendInputRequest) returns (SendInputResponse);
  rpc WatchTaskList (WatchTaskListRequest) returns (stream TaskListEvent);
}
message TaskInfo { task_id, kind, TaskStatusProto status, int32 exit_code, error_message, uint64 created_unix_ms, repeated TaskChannelInfo channels, result_json }
message ListTasksRequest { session_token; daemon_instance_id; }   // no filters
message WatchTaskRequest { session_token; task_id; channel_id; daemon_instance_id; }  // no offset
message TaskOutputEvent { channel_id; bytes data; bool is_replay; TaskStatusProto status; }
message TaskListEvent { bool is_snapshot; oneof event { TaskInfo task_added; TaskInfo task_updated; string task_removed; } }
```
`TaskInfo` carries no `session_id`, no host/daemon id and no labels.

**`.../packages/tddy-daemon-sandbox/src/task_service.rs`** (`TaskServiceImpl`; re-exported as `tddy_session_lifecycle::task_service` through `pub use tddy_daemon_sandbox::*` in `packages/tddy-session-lifecycle/src/lib.rs:31`):
- `list_tasks` does `// TODO(green): filter by session_id once per-session scoping is implemented.` and returns `registry.list()` unfiltered. The token is only checked for authentication.
- `watch_task` refuses a non-empty `daemon_instance_id`. It subscribes to the live channel first, sends `replay_capture()` as one `is_replay: true` event, then loops on `select!{ live_rx.recv(), status_rx.changed() }` and ends with a status event. On `Lagged(n)` it only logs a warning, so bytes are dropped.
- `cancel_task` forwards to a peer through `tddy_daemon_kernel::peer_calls::forward_cancel_task` when the id names another daemon.
- `watch_task_list` sends a snapshot from `list_and_subscribe` followed by live events.

**`.../packages/tddy-daemon/src/runtime/mount_entries.rs`**: lines ~168-185 mount `TaskServiceServer` as `"tasks.TaskService"` from `m.hosted.task_registry` (with `forwarding_to_peers(room, local_instance_id)`). `mount_action_entries` mounts `ActionServiceImpl::new(task_registry, ActionCatalog::new(), …)`. `mount_vm_entry` builds `VmServiceImpl::new(vm_manager, user_resolver, task_registry)`.

**`.../packages/tddy-daemon/src/runtime/mount_host.rs`**: line 396 `let task_registry = connection_arc.task_registry();` with the comment "Get the shared TaskRegistry before handing the impl to the servers". Line 160: `IndexDaemonRegistry::new(…, shared_cli_manager.task_registry())`. `mount.rs:68` holds `Hosted.task_registry`.

**`.../packages/tddy-session-lifecycle/src/connection_service/local_exec_tools.rs:32`**: `pub struct LocalExecTools { task_registry: TaskRegistry, … }`. This is the only place the exec-tool path holds the registry. `ExecToolRpcHandler` (`.../packages/tddy-daemon-rpc/src/exec_tool.rs`) holds `local_exec_tools: LocalExecTools` and **has no TaskRegistry of its own**; grepping tddy-daemon-rpc/src finds no `TaskRegistry`.

### Where tasks are created (TaskBody impls and kinds)

| Kind | Body | File | session_id | Channels |
|---|---|---|---|---|
| `start_session` | `StartTask` | `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-agent-launch/src/start_task.rs`, spawned in `session_coordinate_handlers.rs:~365` | `""` | none (`Vec::new()`); progress goes to an mpsc |
| `close_session` | `CloseTask` | `.../packages/tddy-session-lifecycle/src/connection_service/svc_close_session/close_task.rs`, spawned in `svc_close_session.rs:84` | the session id | one `progress` channel, `TaskChannel::output_only(PROGRESS_CHANNEL_ID, "progress", Combined)`, written line by line in `close_task/steps.rs:37`: `self.progress.write(Bytes::from(format!("{line}\n")))` |
| `vm_build` | `VmBuildTaskBody` | `.../packages/tddy-vm/src/build.rs:1164`, spawned in `service.rs:508` | `""` | `"0"` "build-log" Combined; `write_to_channel(ch, line)` writes `"{line}\n"` |
| `tddy_host_bake` | `TddyHostBuildTaskBody` | `.../packages/tddy-vm/src/service.rs:276`, spawned at 558 | `""` | `"0"` "tddy-host-bake-log" Combined, plus an mpsc progress stream |
| `execute_tool:<Tool>` | `ShellTaskBody` (background), or `create_terminal_task` for every synchronous tool call | `.../packages/tddy-tool-engine/src/shell_tool.rs`, `lib.rs:217` | caller's session | `"0"` "combined" |
| action kind | `ProcessActionBody`, `PipelineActionBody`, `SandboxActionBody` | `.../packages/tddy-actions/src/process_runtime.rs`, `pipeline.rs`, `.../packages/tddy-daemon-sandbox/src/sandbox_action.rs` | given | per ChannelMode |
| other bodies | `LspServerBody`/`ObservedServerBody` (`tddy-lsp/src/server_body.rs`), `PtyTaskBody` (`tddy-pty/src/runtime.rs`), `FailedSpawnBody` (`tddy-terminal-rpc/src/pty_runtime.rs`), `IndexDaemonBody` (`tddy-daemon/src/index_daemon_body.rs`, registry.rs:226), `SemanticIndexTask` (`tddy-semantic-index/src/index_task.rs`), `PopulateCatalogTask` (`tddy-session-catalog/src/populate.rs`) | | | |

`StartTask::run` sends `Started{task_id, daemon_instance_id}` first. It maps `Ok` to `Completed{Some(0)}`, a `Code::Cancelled` status to `Cancelled`, and any other error to `Failed{message}`.

Separate `TaskRegistry::new()` instances that the daemon's list never sees:
- `tddy-build/src/executor.rs:397`, which creates a fresh registry per action and reads `channel("stdout"/"stderr").replay_capture()`.
- `tddy-bsp/src/service.rs:69`.
- `tddy-index-daemon/src/main.rs:179`.
- `tddy-cli-sessions/src/cli_session_manager.rs:151` (default constructor).
- `tddy-session-store/src/session_actions/runtime.rs:48`, a per-session map.

### The `tddy-task` dependents (Cargo.toml grep)

tddy-session-split, tddy-bsp, tddy-lsp, tddy-index-daemon, tddy-zed-extensions, tddy-livekit-compat-tests, tddy-agent-launch, tddy-session-actions, tddy-session-driver, tddy-daemon-sandbox, tddy-vm, tddy-tool-engine, tddy-daemon-kernel, tddy-pty, tddy-host-service, tddy-coder-cli, tddy-lsp-executor, tddy-semantic-index, tddy-subagent-worktree, tddy-sandbox-app, tddy-cli-sessions, tddy-model-registry, tddy-build, tddy-testing-commons, tddy-daemon, tddy-session-lifecycle, tddy-coder, tddy-spawn, tddy-daemon-rpc, tddy-session-catalog, tddy-actions, tddy-worktree-service, tddy-code-restructuring, tddy-terminal-rpc, tddy-session-store, tddy-sandbox-runner. The workspace member is listed at `Cargo.toml:95`.

### Session start progress, the start ledger and remote calls

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-service/proto/session.proto`**
- `rpc StartSession(StartSessionRequest) returns (StartSessionResponse);` is unary and is not a task.
- `rpc StreamStartSession(StartSessionRequest) returns (stream StartSessionEvent);` is server-streaming.
- `rpc CloseSession(CloseSessionRequest) returns (stream CloseSessionEvent);`
- `message StartSessionEvent { oneof event { attachment_progress=1; result=2; phase=3; keep_alive=4; clone_progress=5; StartTaskStarted started=6; StartRemoteCall remote_call=7; worktree_ready=8; StartRemoteCallActivity remote_call_activity=9; } }`
- `StartRemoteCall { host, command, duration_ms, Outcome{EXITED,TIMED_OUT,UNREACHABLE}, exit_code, stderr_tail, call_id }`
- `StartRemoteCallActivity { uint64 call_id; oneof activity { StartRemoteCallStarted started; string stderr_line; } }`
- `StartKeepAlive` exists because "a relay ends after 30 s without a frame".
- **There is no `GetSessionStart` RPC.** `GetSessionStart` is an exec tool name (`pub const GET_SESSION_START: &str = "GetSessionStart"` in start_ledger.rs).

**`.../packages/tddy-tool-engine/src/start_ledger.rs`**: the start ledger is **polling over a JSON file**.
- The ledger dir is `{session_dir}/artifacts/session-starts/{start_id}.json`, kept under the orchestrator's session directory.
- Types:
  ```rust
  pub struct StartHandle { start_id, task_id, daemon_instance_id }
  pub enum StartState { Running, Succeeded, Failed, Cancelled }
  pub struct StartLedgerRecord { start_id, task_id, daemon_instance_id, state, step: Option<StartStep>, clone_progress, session_id, branch, worktree, error, updated_at_unix_ms, display_name, remote_calls: Vec<RemoteCallRecord>, in_flight_remote_calls: Vec<InFlightRemoteCall>, base_commit, base_behind }
  ```
- Functions:
  ```rust
  StartLedger::in_session_dir(_on)
  StartLedger::recovered_in_session_dir(session_dir)   // marks leftover Running records Failed once per process
  StartLedger::read(start_id)
  StartLedger::recover_interrupted()
  persist(record)                                       // fs.write_atomic
  begin_recorded_start[_with](ledger, events: Stream<Result<StartSessionEvent, Status>>, details)
  ```
  `begin_recorded_start_with` reads the first event (which must be `Started`), mints `start-{ms}-{pid}-{seq}`, persists the record, then `tokio::spawn(record_until_end(...))`. That loop folds each event with `progress_fold::apply_progress` and persists on every change.
- `remote_calls.rs`: `MAX_REMOTE_CALLS = 50`. `RemoteCallRecord { host, command, duration_ms, outcome, exit_code, stderr_tail }`; `InFlightRemoteCall { call_id, host, command, last_stderr }`. Only the **last stderr line** of an in-flight call is kept, not the full output.

**`.../packages/tddy-remote-shell/src/recorded.rs`**: `RecordedShell::new(inner: Arc<dyn RemoteShell>, sink: Arc<dyn RemoteCallSink>)`.
```rust
pub trait RemoteCallSink: Send + Sync {
  fn started(&self, call: RemoteCallStart) {}
  fn output(&self, id: RemoteCallId, line: String) {}   // stderr line, scrubbed, tail-cut
  fn report(&self, call: RemoteCallReport);
}
```
Call ids come from a process-global `AtomicU64` starting at 1.

**`.../packages/tddy-remote-shell/src/lib.rs`**: `trait RemoteShell { address(); agent_forwarding(); async exec(ExecRequest) -> Result<ExecOutput,RemoteShellError>; async exec_observed(req, &dyn ExecObserver); async exec_streamed(cmd) -> StreamedExec; interactive(cmd) -> InteractiveCommand; read_file; write_file }`. `ExecObserver::stderr_line(&self, &str)` sees **stderr lines only**; stdout is returned whole at the end. `LineObserver` splits on `\n` and strips `\r`. Transports: `SshShell`, `CoderShell`, `LocalShell`, `PinnedAgentShell`. Their process spawns are at `coder.rs:228,270`, `ssh.rs:85`, `local.rs:41` and `coder/one_shot.rs:287`. `child.rs::run_to_end(command, program, stdin, deadline, address, request_command, observer)` is the shared child runner inside this crate.

**`.../packages/tddy-agent-launch/src/cli_session_worktree.rs:300-380`**: `ProgressCalls(Option<WeakUnboundedSender<Result<StartSessionEvent,Status>>>)` implements `RemoteCallSink`. Its three methods map to `AttachmentProgressSink::streaming(tx).remote_call_activity(...)` (Started / StderrLine) and `.remote_call(...)`.

**`.../packages/tddy-session-files/src/attachment_progress.rs:100-160`**: `AttachmentProgressSink` provides `keep_alive`, `clone_progress`, `remote_call`, `remote_call_activity` and `worktree_ready`. Each sends a `StartSessionEvent` on its `tx`.

**`.../packages/tddy-agent-launch/src/conversation_start.rs:45-125`**: `begin_recorded_start(request, os_user, ledger)` calls `stream_start_session_at_session_coordinate`, then `begin_recorded_start_with(ledger, events, Some(StartedSessionListings))`. `cancel_recorded_start(ledger, start_id, token)` cancels the local task when `record.daemon_instance_id` is this daemon, otherwise `forward_cancel_task` over the common room.

**`spawn_conversation_status`**: the MCP path in `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-tools/src/server.rs:790` runs `relay_to_daemon(..., conversation_start_request_json("conversation-start-status", start_id))` over `TDDY_SOCKET`. The daemon side is `.../packages/tddy-host-service/src/host_session_service.rs:239` `handle_conversation_start_status`, which calls `GrillMeConversationSpawnHandler::conversation_start_status` in `.../packages/tddy-agent-launch/src/conversation_spawn_handler.rs:110`, which does `StartLedger::recovered_in_session_dir(orchestrator_session_dir).read(start_id)` and serialises the record.

**`.../packages/tddy-session-create-web/src/hooks/useSessionAttachments.ts:397-430`**: the web consumer of `StreamStartSession`:
```ts
for await (const event of client.streamStartSession(request)) {
  if (cancelledRef.current) return null;
  if (event.event.case === "attachmentProgress") {...}
  else if (event.event.case === "result") { result = event.event.value; }
  else if (event.event.case === "started") { onStarted?.(event.event.value); }
  else { setStartProgress((current) => startProgressAfter(current, event)); }
}
```
The hook's comment matters: "the LiveKit transport accepts a signal for server-streaming calls and never reads it, so aborting would look correct here and be a no-op in production." `startProgress.ts` handles only the `phase` and `cloneProgress` cases. **The web UI does not render `remoteCall`/`remoteCallActivity`**; only the agent-side ledger keeps them. Cancel goes through `taskClient.cancelTask({sessionToken, taskId, daemonInstanceId})` in `.../packages/tddy-session-create-web/src/useCreateSessionSubmit.ts:146`.

### Tool engine and tool registration

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-tool-engine/src/catalog.rs`**: `pub struct ToolDef { name: String, description: String, input_schema_json: String }`. `tool_catalog()` lists the 10 base tools: Read, Write, StrReplace, Delete, Grep, Glob, Shell, Await, ReadLints, SemanticSearch.

**`.../packages/tddy-tool-engine/src/project_home_catalogue.rs`**:
- `pub(crate) fn tool_def(name, description, schema: serde_json::Value) -> ToolDef` is the helper every family uses.
- `is_project_home_tool(name)` is one big `matches!` that includes `GET_SESSION_START` and `CANCEL_SESSION_START`.
- `SessionToolRole { ProjectHome, ConversationSpawner, Ordinary }`; `is_conversation_spawner_tool` covers the six start/answer tools.
- `session_offered_catalog_for(role, choices)`; `project_home_catalog_with(start_schema)` chains `tool_catalog().filter(is_project_home_allowed_tool)`, `project_home_tool_defs_with`, `project_home_git_tool_defs`, `stack_tool_defs`, `stack_git_tool_defs`, `session_message_tool_defs`, `session_file_tool_defs`, `base_freshness_tool_defs`, `request_path_access_tool_def`, `orchestrator_lsp_tool_defs` and `lsp_root_tool_defs`.
- The `GET_SESSION_START` def:
  ```rust
  tool_def(GET_SESSION_START, "Read a start by start_id: its state (running, succeeded, failed or cancelled), the step it is in ...",
    json!({"type":"object","properties":{"start_id":{"type":"string"}},"required":["start_id"]}))
  ```

**`.../packages/tddy-tool-engine/src/project_home_tools.rs`**: `#[async_trait] pub trait ProjectHomePort` includes `start_session`, `get_session_start(home_session_id, start_id) -> anyhow::Result<StartLedgerRecord>` and `cancel_session_start`. `execute_project_home_tool(port, home: &HomeCaller, tool_name, args_json) -> ToolOutcome` dispatches with a `match tool_name`.

**`.../packages/tddy-tool-engine/src/work_queue_tools.rs`** and **`work_queue_tools/defs.rs`**:
- Constants: `PR_STACK_STATUS = "work_queue_status"`, `PR_ADD_PLANNED = "work_item_add"`, and so on. `WORK_QUEUE_TOOL_NAMES: [&str; 10]`.
- `is_stack_tool(name)` unions the per-family name arrays (link, annotation, file, lineage, waves, commit_flow, schedule, work_group).
- `is_stack_tool_offered_to(access: WorkQueueAccess, tool)` gives Owner every tool and Addressed only the reads.
- `#[async_trait] pub trait WorkQueueToolPort { fn daemon_instance_id(); async list_stacks; async access_to(caller, queue_id) -> Result<WorkQueueAccess,String>; async run_stack_op(scope, op: WorkQueueOp) -> Result<Value,String>; }`
- `pub async fn execute_stack_tool(port, caller: &WorkQueueCaller, tool_name, args_json) -> ToolOutcome`
- `defs.rs::stack_tool_defs()` builds the defs with `tool_def(PR_STACK_STATUS, "...", stack_object(json!({}), &[]))`; every def takes `TARGET_DAEMON_INSTANCE_ID`.
- **Gating is per queue, not per role**: "Who is offered them follows the queue, never a role (`#workqueue` 5/14)".

**`.../packages/tddy-tool-engine/src/read_only.rs`**: `is_project_home_allowed_tool(name)` is the OR of `is_read_only_tool` (Read, Grep, Glob, ReadLints, SemanticSearch), `is_project_home_tool`, `is_project_home_git_tool`, `is_stack_tool`, `is_stack_git_tool`, `is_session_message_tool`, `is_session_file_tool`, `is_base_freshness_tool`, `is_path_access_tool`, `is_orchestrator_lsp_tool` and `is_lsp_root_tool`. `project_home_allowed_tools()` maps these to `mcp__tddy-tools__*` names for claude's `--allowedTools`.

**`.../packages/tddy-daemon-rpc/src/exec_tool/role_guard.rs`**: `reject_non_read_only_tool_for_project_home` reads `.session.yaml` metadata. When `session_role` is an orchestrator role and `!is_project_home_allowed_tool(tool)` (and the call is not a granted write), it returns `PermissionDenied("a project-home session is read-only")`.

**`.../packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`**: `run_locally(req, sessions_base, worktree_root)` is the ordered family dispatch:
```text
is_stack_git_tool → run_stack_git_tool
is_stack_tool → run_stack_tool
is_path_access_tool → …
is_lsp_root_tool → …
run_orchestrator_lsp
is_base_freshness_tool → …
is_session_message_tool → …
run_in_orchestrator_reach
run_granted_write
is_session_file_tool → …
is_inbox_watch_call → …
is_automation_tool → run_automation_tool
!is_project_home_tool && !is_project_home_git_tool → local_exec_tools.run_exec_tool_locally
else → project_home_caller() (role gate), refuse_a_spawner_outside_its_own_sessions, refuse_a_deleted_project, served_on_target_host (forward to a peer) or project_home_port(...).execute(&home, req), record_call
```
`session_tool_catalog` reads the metadata, then `session_offered_catalog_for(session_tool_role(&metadata), start_choices)`, then `with_work_tools_offered_to(catalogue, access)`.

**`.../packages/tddy-daemon-rpc/src/exec_tool/project_home/caller.rs`**: `orchestrator_caller(sessions_base, session_id, tool_name) -> Result<HomeCaller, Status>` allows ProjectHome only. `project_home_caller(...) -> (HomeCaller, SessionToolRole)` allows ProjectHome, or ConversationSpawner when `is_conversation_spawner_tool` / `_scoped_tool` matches.

**`.../packages/tddy-daemon-rpc/src/exec_tool/project_home/automations.rs:92`**: the newest family (`#automations`) and a template for a new one:
```rust
pub(super) async fn run_automation_tool(&self, req, sessions_base) -> Result<ExecuteToolResponse, Status> {
  let caller = orchestrator_caller_of(sessions_base, req)?;
  let port = self.project_home_port(req, os_user, sessions_base, None, local_id)?;
  let outcome = match caller { None => not_an_orchestrator(&req.tool_name), Some(home) => execute_automation_tool(&port, &home, &req.tool_name, &req.args_json).await };
  Ok(ExecuteToolResponse{...})
}
```
`automation_tools.rs` has `AUTOMATION_TOOL_NAMES`, `is_automation_tool`, `automation_tool_defs()`, `trait AutomationToolPort: ProjectHomePort` and `execute_automation_tool`.

**`.../packages/tddy-tools/src/exec_tool_admission.rs`**: MCP-side advertisement. `project_home_remote_tool_defs()` chains `project_home_tool_defs()`, git, stack, stack git, session message, session file, base freshness, path access and the LSP defs. `tools/list` filters these by the daemon's `ListExecTools` answer. **A new exec tool family must be added to this chain** as well as to `project_home_catalog_with` and `is_project_home_allowed_tool`. `.../packages/tddy-tools-cli/tests/mcp_tool_advertisement_audit.rs` pins the static surface names (31 or 34 tools).

**`.../packages/tddy-tool-engine/src/shell_tool.rs`**:
- The background `Shell` (`block_until_ms == 0`) spawns `ShellTaskBody` with channel `"0"` combined. The body runs `contained_shell::run_contained(..)` **to the end**, then writes stdout and then stderr in one go, so **output is not live**.
- `tool_await(args, registry)` accepts `job_id` or `task_id` and `timeout_ms` (default 30000). It waits on `status_watch` with a timeout and returns `{stdout: channel("0").replay_capture(), exit_code, completed}`. **There is no session scoping**: any task id in the registry is readable.
- In `lib.rs:217`, every synchronous tool call is registered through `create_terminal_task("execute_tool:<name>", …)`.

### Output buffers and paging that could be reused

- **`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-terminal-rpc/proto/terminal_session.proto`**:
  - `rpc StreamTerminalOutput(StreamTerminalOutputRequest) returns (stream SessionTerminalOutput);` with `StreamReplayMode { TAIL=0; FROM_OFFSET=1; SNAPSHOT=2 }` and `from_offset`.
  - `rpc GetTerminalHistory(GetTerminalHistoryRequest{from_offset, until_offset, max_bytes}) returns (stream TerminalHistoryChunk{data, start_offset, end_offset, at_oldest, at_end});`
  - This is the offset-paged byte protocol over `TerminalCapture`. Implemented in `packages/tddy-terminal-rpc/src/bridge.rs`, `packages/tddy-cli-sessions/src/cli_session_manager/pty_terminal_service.rs` and `packages/tddy-service/src/terminal_service.rs`.
- **`.../packages/tddy-tool-engine/src/read_window.rs`**: `line_window(content, offset: Option<u64>, limit: Option<u64>) -> Value {content, truncated, total_lines}`, the line-offset paging the `Read` tool uses.
- **`.../packages/tddy-tool-engine/src/search_window.rs`**: `result_window(results, limit)` answers `{…, truncated, total}` for Grep/Glob.
- **`.../packages/tddy-tool-engine/src/session_follow.rs`**: cursor paging (`cursor`, `limit` up to `FOLLOW_PAGE_MAX`; answers `items, next_cursor, has_more, clamped_to`) for `ReadSessionActivity` and `ReadSessionTranscript`.
- **`.../packages/tddy-tool-engine/src/project_home_terminal_tools.rs`**: `ReadSessionTerminal` returns the screen text grid (`lines, cursor, cols, rows, offset`), built from `TerminalCapture::text_grid()`.
- **tddy-build**: `.../packages/tddy-build/src/executor.rs:397` uses a throwaway `TaskRegistry` plus `ProcessRuntime` and reads `replay_capture()`. It does not page, and its 64 KiB limit truncates long output.
- **`.../packages/tddy-spawn/src/clone_run.rs`** and **`git_progress.rs`**: a git clone runner that reads stderr live, parses `GitProgress` with a `ProgressThrottle`, keeps `ERROR_TAIL_LINES = 8`, and kills the process group on stop.
- **`.../packages/tddy-tool-engine/src/contained_shell.rs`**: "The one way this engine starts a child process". It nulls stdin, gives the child its own process group, and on timeout sends SIGTERM then SIGKILL to the group. It returns whole `Output` with no streaming.

### Web streaming

**`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-workspace-web/src/tasks/useTaskChannelStream.ts`**: the concrete server-streaming hook:
```ts
const client = useDaemonClient(TaskService);
const stream = client.watchTask({ sessionToken, taskId, channelId, daemonInstanceId: "" }, { signal: controller.signal });
for await (const event of stream) { if (event.data.length > 0) { setOutput(prev => prev + decoder.decode(event.data, {stream:true})); } }
```
**`useTaskListStream.ts`** wraps `watchTaskList` in a reconnect loop (250 ms floor, exponential backoff up to 30 s) and applies `taskAdded`/`taskUpdated`/`taskRemoved` to a `Map`. The UI files are `TaskChannelOutput.tsx`, `TaskDrawer.tsx`, `TaskDrawerItem.tsx` (cancel), `TasksScreen.tsx` and `tasksRoutes.ts`.

**`.../packages/tddy-client-web/src/ports/clients.tsx`**: `useDaemonClient(service)` resolves to `useDaemonClientFor(service, selectedInstanceId)`, then `useHostClient`, then `HostConnection.clientFor(service)` through the `ConnectionProviderRegistry`. The comment: "without knowing which wire (HTTP, Tauri IPC, LiveKit) the app chose".

**`.../packages/tddy-web/src/app/rpc/daemonTransport.ts`**: the serving daemon is reached with `createConnectTransport({ baseUrl: \`${origin}/rpc\`, useBinaryFormat: true, interceptors })`, or with `createTauriTransport` (webview IPC) on desktop. Other daemons are reached over LiveKit with `packages/tddy-livekit-rpc-web/src/transport.ts`, a tddy-rpc envelope over the data channel on topic `"tddy-rpc"`; its `stream()` delegates to `EnvelopeTransport.stream`. `packages/tddy-rpc-web/src/envelope-transport.ts` is the shared envelope layer.

### Process spawning, the PR #1119 runners, and process-runner abstractions

**PR #1119 doc** (`docs/dev/todo/2026-12-04-udoo-daemon-fetch-publickey-investigation.md` on branch `origin/investigate/udoo-daemon-fetch-publickey`; not in this worktree). The six runners it names:
1. `tddy-git/src/remote.rs` `git_remote_command`: start fetches, chain base fetch, push new branch, project registry base resolve.
2. `tddy-worktree-service/src/worktree_sync.rs` `run_git` / `fetch_upstream`.
3. `tddy-worktree-service/src/home_worktree.rs` `git` / `fetch_ref` (plus `base_freshness.rs:51,57`).
4. `tddy-worktree-service/src/session_git_ops/run.rs` `Git`, which adds a per-command token helper for HTTPS push.
5. `tddy-work-queue/src/git_ops.rs` `run_git` / `fetch_ref`.
6. `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs` `git` (called through `git_work/queue_ports.rs:89`).

The clone path that works by contrast: `tddy-agent-launch/src/clone_planner.rs:120` → `tddy-spawn/src/clone_env.rs` (exports `SSH_AUTH_SOCK`) → `tddy-git-clone`. The doc's ranked fix is "One daemon git runner for every remote operation … into one `tddy-git` builder".

Verified in this tree:
- `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-git/src/remote.rs:41`:
  ```rust
  fn git_remote_command(repo_root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(repo_root).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    if let Some(Some(ssh)) = GIT_SSH_COMMAND.get() { cmd.env("GIT_SSH_COMMAND", ssh); }
    cmd
  }
  ```
- `.../packages/tddy-worktree-service/src/worktree_sync.rs:89`: `Command::new("git").args(args).current_dir(worktree).env("GIT_TERMINAL_PROMPT","0").output()`. It does not null stdin and ignores `ssh_command`.

`Command::new("git"|"coder"|"ssh"|program)` hit counts per file (non-test): `tddy-git/src/remote.rs` 43, `tddy-session-worktree/src/worktree.rs` 16, `tddy-git/src/worktree.rs` 10, `tddy-worktree-service/src/worktrees.rs` 8, `tddy-projects/src/project_storage.rs` 4, `tddy-workflow-recipes/src/review/git_context.rs` 4, `tddy-code-restructuring/src/apply.rs` 4, `tddy-worktree-service/src/worktree_files.rs` 3, `tddy-git/src/rev.rs` 3, `tddy-session-actions/.../spawn.rs` 3, and about 45 more single-site files across worktree-service, work-queue, session-*, daemon-rpc, agent-launch and tool-engine (`reach.rs`, `project_home_diff.rs`, `contained_shell.rs`).
- VM: `tddy-vm/src/qemu.rs:553` spawns `qemu-system-*` (stdio piped to a serial console with a stderr log path), and `qemu.rs:719,763,787` run `scp`/`ssh`. `tddy-vm/src/build.rs` runs docker, cp and chmod.
- Remote shell: `tddy-remote-shell/src/coder.rs:228,270`, `ssh.rs:85`, `local.rs:41`.

Process-runner abstractions that exist today (none shared daemon-wide):
- **`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-actions/src/process_runtime.rs`**: `ProcessRuntime::spawn(registry: &TaskRegistry, spec: ActionSpec, session_id) -> Result<Arc<TaskHandle>, ActionError>`. Channels come from `ChannelMode` (None / Combined `"0"` / StdoutStderr `"stdout"`+`"stderr"` / Pty). **But the body does `read_to_end` on stdout, then on stderr, then writes each channel once.** It is not a live stream, and a child that fills its stderr pipe while stdout is still being read could deadlock. Cancel calls `child.kill()`. The result is set through `apply_result_kind`.
- `tddy-remote-shell` `child::run_to_end` plus `ExecObserver`: a live line callback for stderr only, with a deadline kill.
- `tddy-tool-engine` `contained_shell::run_contained[_argv]`: process group, null stdin, budget kill; whole output only.
- `tddy-spawn` `clone_run`: live stderr parsing for git clone only.
- `tddy-vm` `bake_tddy_host_image`: a line callback into a bounded mpsc (`BAKE_LINE_BACKLOG`); it counts dropped lines, writes them to the task channel with `write_to_channel` and to a typed progress stream.

### Other files read

- `packages/tddy-vm/src/service.rs`: `start_vm`/`stop_vm` are **unary**. They call `self.manager.start(&req.name)` / `.stop(...)` and return state with no task and no output. `build_vm_image` and `build_tddy_host_image` are tasks plus server streams.
- `packages/tddy-service/proto/host.proto`: HostService RPCs are ListEligibleDaemons, ListKnownHosts, GetHostTooling, StreamHostPrompts, AnswerHostPrompt, AddHostKey, ListHostKeyCandidates, ListSshConfigHosts, ListCoderWorkspaces, ListDerivedHosts, StreamHostStats. **There is no host start/stop RPC.**
- `packages/tddy-daemon-kernel/src/peer_calls.rs`: `forward_stream_start_session` uses the generic `room.forward_server_stream_to_peer(peer, "session.SessionService", "StreamStartSession", bytes, decode)`. Also present: `forward_close_session`, `forward_stream_execute_tool`, `forward_stream_read_host_document`, and unary `forward_cancel_task`. **A generic server-stream forward exists now**, so the doc's reason for WatchTask being local-only ("forward_to_peer … is unary-only") is out of date.
- `packages/tddy-daemon-rpc/src/exec_tool/result_frames.rs`: `StreamExecuteTool` splits a *completed* result into `EXEC_TOOL_FRAME_BYTES` frames. Exec tools have no incremental output.
- `docs/dev/1-WIP/2026-12-04-host-lifecycle-whole-work-initial-discovery.md`: an untracked stub ("Combined Conclusions _(pending)_"). Branch HEAD is `fd2b5c133`.

---

### 3. Searches run and notable hits

| Pattern | Scope | Notable hits |
|---|---|---|
| `tddy-task` | `**/Cargo.toml` | 36 dependents (list in section 2) |
| `TaskServiceImpl\|impl.*TaskService for` | `packages/**/*.rs` | `tddy-daemon-sandbox/src/task_service.rs` (impl); `tddy-daemon/src/runtime/mount_entries.rs` (mount) |
| `TaskRegistry::new()` | non-test `*.rs` | bsp `service.rs:69`, index-daemon `main.rs:179`, cli-sessions `cli_session_manager.rs:151`, build `executor.rs:397`, sandbox-app `main.rs:627,664`, coder `run.rs:1642,2075,3272`, terminal-rpc `local_pty_relay.rs:81`, session-store `session_actions/runtime.rs:48` |
| `task_registry\|TaskRegistry` | tddy-daemon, daemon-kernel, daemon-rpc src | `mount.rs:68`, `mount_host.rs:160,396,427`, `mount_entries.rs:141,240,270`, `index_daemon/registry.rs:45,65`; none in daemon-rpc |
| `.spawn(` lines / `registry.spawn(` / `create_terminal_task(` | `*.rs` | `agent-launch/session_coordinate_handlers.rs:367`, `svc_close_session.rs:84`, `vm/service.rs:508,558`, `tool-engine/shell_tool.rs:62,101`, `daemon/index_daemon/registry.rs:226`, `lsp/registry.rs:189`, `actions/process_runtime.rs:28`, `pipeline.rs:36`, `daemon-sandbox/sandbox_action.rs:46`, `terminal-rpc/pty_runtime.rs:117`, `coder/run.rs:1644` |
| `TaskBody for` | `*.rs` | 17 implementations (listed in section 2) |
| Kind strings | `*.rs` | `START_TASK_KIND="start_session"`, `CLOSE_TASK_KIND="close_session"`, `"vm_build"`, `"tddy_host_bake"`, `format!("execute_tool:{tool_name}")` |
| `rpc (GetSessionStart\|StreamStartSession\|…)` | `*.proto` | only `session.proto:26,36,71` |
| `session_start\|SessionStart\|start_id\|remote.call` | `*.proto` | `session.proto:598,600,637,649,1041,1083` |
| `GetSessionStart\|spawn_conversation_status\|start_ledger\|…` | rs/proto/ts | tool-engine `start_ledger*`, `project_home_*`, tddy-tools `server.rs`/`cli`, agent-launch `conversation_start.rs`, `conversation_spawn_handler.rs`, `cli_session_worktree.rs`, daemon-rpc `exec_tool/project_home*` |
| `RemoteCallActivity\|RemoteCallSink\|…` | `*.rs` | `cli_session_worktree.rs:314-368`, `start_deadline.rs:226`, `attachment_progress.rs:133`, `tddy-remote-shell/src/recorded.rs` |
| `streamStartSession\|remoteCallActivity` | `*.ts(x)` | `useSessionAttachments.ts:397` (prod); cypress fixtures otherwise; no prod `remoteCall` rendering |
| `watchTaskList\|watchTask(\|cancelTask(\|TaskService` | web TS | `tddy-workspace-web/src/tasks/useTaskListStream.ts:32`, `useTaskChannelStream.ts:29`, `TaskDrawerItem.tsx:45`, `useCreateSessionSubmit.ts:146`, `WorkQueueView.tsx:73`, `useSessionsDrawerClients.ts:52`, `useSessionsDrawerOwningHost.ts:38` |
| `"work_queue_status"\|work_item_*` constants | `*.rs` | `work_queue_tools.rs:48-56`, `work_queue_schedule_tools.rs:6,8`, `work_item_annotation_tools.rs:9-11`, `work_queue_land_tools.rs:9`, `work_item_link_tools.rs:9-12`, `work_item_commit_flow_tools.rs:9-10`, `work_item_file_tools.rs:15-17`, `work_item_git_tools.rs:36-41` |
| `is_project_home_tool(\|is_stack_tool(\|…` | `*.rs` | `daemon-rpc/exec_tool/project_home.rs:141,184,314`, `project_home_remote.rs:60-93,224`, `project_home/caller.rs:57`, `session-lifecycle/svc_list_exec_tools_wiring.rs:115,238`, `tddy-tools/src/server.rs:354`, `read_only.rs:26,28` |
| `spawn_conversation_status` | `*.rs` | `tddy-tools/src/server.rs:361,790`, `cli/spawn_conversation.rs:23,53`, `tddy-tools-cli/src/main.rs:49,245` |
| `conversation-start-status` | `*.rs` | `host-service/host_session_service.rs:242`, `tddy-toolcall/src/toolcall/client.rs:52` |
| `Command::new("git"\|"coder"\|"ssh"\|program…)` | non-test `*.rs` | per-file counts in section 2 |
| `Command::new` | tddy-remote-shell, tddy-vm | `coder.rs:228,270`, `local.rs:41`, `ssh.rs:85`, `one_shot.rs:287`, `qemu.rs:553,719,763,787`, `build.rs:346,355,375,402,451,465` |
| `next_offset\|"tail"\|replay_before\|RingBuffer\|VecDeque<String>` | rs/proto | `terminal-rpc/src/bridge.rs` 7, `service/src/terminal_service.rs` 5, `cli-sessions/.../pty_terminal_service.rs` 5, `supervisor/src/streamed.rs` 2, `spawn/src/spawner.rs` 2 |
| `rpc StreamTerminalOutput\|GetTerminalHistory\|from_offset\|until_offset` | `*.proto` | `tddy-terminal-rpc/proto/terminal_session.proto:15,23,61,139,176,180` |
| `ListTasks\|GetTask\|WatchTask\|TaskRegistry\|"task_id"` | tool-engine, daemon-rpc src | only `catalog.rs` (Await schema), `lib.rs`, `shell.rs`, `shell_tool.rs`, `tool_call_log.rs`, `project_home_tools.rs` (task_id in the StartSession reply). **No generic task tool.** |
| `fn run_exec_tool_locally` | `*.rs` | `session-lifecycle/.../local_exec_tools.rs:107` (holds `task_registry`) |
| `StartHost\|stop_host\|"start"\|…` | remote-shell, host-service, hosts-web | none for lifecycle; only `StartHostStream` (a desktop stream) mentions |

---

### 4. Findings

**1. What a task is.**
- A task is an in-memory `TaskHandle`: a UUIDv7 `TaskId`, a free-form `kind`, `session_id` (often `""`), `created_unix_ms`, a `TaskStatus` (Pending/Running/Completed{exit_code}/Failed{message}/Cancelled), 0..N `TaskChannel`s, a `CancellationToken`, a pid list and `result_json`. A body implements `TaskBody::run(ctx) -> TaskStatus`.
- Output capture is per channel: a broadcast with 256 slots (a slow reader drops bytes on `Lagged`) plus a 64 KiB `TerminalCapture` ring with absolute byte offsets and `replay_last/before/from` paging. The ring also runs a VT screen model.
- Retention: a terminal task is evicted after 5 minutes, and at most 200 terminal tasks are kept (oldest first). Every `execute_tool` call creates a terminal task, so a busy daemon will push other finished tasks (such as a host start) out of that 200-slot window quickly.
- Nothing is persisted except through `CaptureRecording`, which nothing uses for tasks today.
- Waiting is through `status_watch()` (a watch channel); the `Await` exec tool and the `WatchTask` RPC use it.
- Cancellation: the token, then a 5 s grace, then SIGTERM and SIGKILL to direct PIDs only.
- The daemon has one shared registry (CliSessionManager's, through `connection_arc.task_registry()`), used by TaskService, ActionService, VmService, the model ACP entry, the index daemon and `LocalExecTools`. Some crates build private registries that never appear in `ListTasks`.

**2. RPC gaps.**
- `TaskService` (`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-service/proto/tasks.proto`; handler `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-daemon-sandbox/src/task_service.rs`) has no list filters (kind, host, session, state), and `ListTasks` ignores session scoping (TODO).
- `TaskInfo` has no `session_id`, host or labels.
- `WatchTask` replays the whole ring then streams live. It takes no offset, has no tail/limit, and cannot go to a remote daemon.
- There is no RPC for grep, tail or paged reads of task output.

**3. Session start progress is streamed, then folded into a polled file.**
- `StreamStartSession` is server-streaming. The start runs as a `start_session` task with **no channels**; progress goes as typed `StartSessionEvent`s on an mpsc: phase, clone_progress, keep_alive, worktree_ready, remote_call, and remote_call_activity (started / stderr_line).
- Remote calls come from `RecordedShell` + `RemoteCallSink`; `ProgressCalls` in `cli_session_worktree.rs` turns them into events.
- For agents, `begin_recorded_start_with` folds the stream into `{orchestrator_session_dir}/artifacts/session-starts/{start_id}.json`. `GetSessionStart` (exec tool) and `spawn_conversation_status` (MCP, over the TDDY_SOCKET relay to `host_session_service`) read that file: it is polled.
- The ledger keeps at most 50 finished remote calls with a stderr tail, plus only the last stderr line of each in-flight call. It is not a full log.
- The web consumes the stream with `for await` in `useSessionAttachments.ts` and renders only phase and clone progress. Cancel uses `TaskService.CancelTask` with the `started` task id.

**4. No generic task tool exists for agents.**
- The only task-touching exec tools are `Shell` with `block_until_ms: 0` (spawns a task) and `Await` (waits on any `job_id`/`task_id` with no session scope, returning the whole 64 KiB ring).
- How tools are declared: a constants module (`pub const NAME`), an `is_<family>_tool(name)` predicate, `<family>_tool_defs() -> Vec<ToolDef>` built with `tool_def(name, desc, json!(schema))`, a port trait, and `execute_<family>_tool(port, caller, name, args_json) -> ToolOutcome`.
- To register a family, add it to:
  - `project_home_catalog_with` (`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-tool-engine/src/project_home_catalogue.rs`)
  - `is_project_home_allowed_tool` (`.../packages/tddy-tool-engine/src/read_only.rs`), otherwise `role_guard.rs` refuses it for orchestrators
  - a branch in `ExecToolRpcHandler::run_locally` (`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-daemon-rpc/src/exec_tool/project_home.rs`)
  - `project_home_remote_tool_defs` (`/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-tools/src/exec_tool_admission.rs`), for MCP advertisement
- Role gating comes from the session's own `.session.yaml` through `session_tool_role(&metadata)` → `SessionToolRole`: `orchestrator_caller` (ProjectHome only) or `project_home_caller` (ProjectHome, or ConversationSpawner for allow-listed names). Work-queue tools are gated per queue through `WorkQueueAccess` (Owner/Addressed), not per role.
- `ExecToolRpcHandler` does not hold the TaskRegistry; only `LocalExecTools` does, so a task tool family needs the registry threaded in.

**5. Reusable pieces for task output.**
- `TerminalCapture` offsets and `CaptureChunk` paging (`replay_from/before/last`). `GetTerminalHistory` and `StreamTerminalOutput` `FROM_OFFSET` are a ready-made pattern for an offset-paged byte protocol.
- `CaptureRecording` gives atomic on-disk persistence with the same paging.
- `read_window::line_window` and `search_window::result_window` give line offset/limit and grep-style windows with `{truncated, total}`.
- `session_follow` gives cursor paging (`next_cursor`, `has_more`, `clamped_to`).
- Limits:
  - The 64 KiB cap is small for host start logs.
  - `TerminalCapture`'s VT model and escape-sequence handling are overhead for plain logs.
  - The close task's `progress` channel is the closest existing example of line-oriented task output.

**6. How the web streams.**
- Connect-RPC server streaming through one `Transport` abstraction:
  - HTTP binary Connect at `{origin}/rpc` for the serving daemon
  - Tauri webview IPC on desktop
  - LiveKit data-channel envelope (`tddy-livekit-rpc-web` over `tddy-rpc-web`'s `EnvelopeTransport`) for other daemons
- Clients come from `useDaemonClient(Service)` / `useDaemonClientFor(Service, instanceId)` in `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-client-web/src/ports/clients.tsx`.
- Concrete example: `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-workspace-web/src/tasks/useTaskChannelStream.ts` (`client.watchTask(...)`, `for await`, `TextDecoder`), and `useTaskListStream.ts` (watchTaskList plus a reconnect loop).
- Caveat: the LiveKit transport ignores `AbortSignal` on server streams.
- There is no generic "events" subscription. Each domain has its own streaming RPC: WatchTaskList, StreamHostStats, StreamHostPrompts, WatchTerminalControl, StreamStartSession, and so on.
- Server-to-peer stream forwarding exists generically (`CommonRoom::forward_server_stream_to_peer` in `/Users/mantasi/Code/tddy-coder/.worktrees/feat-hosts-roster-and-lifecycle/packages/tddy-daemon-kernel/src/peer_calls.rs`) but is not wired for WatchTask or WatchTaskList.

**7. External process spawning.**
- There is no daemon-wide process runner that captures stdout/stderr live into a task channel.
- `tddy-actions::ProcessRuntime` is the closest, a task-backed runner, but it reads stdout to the end, then stderr, then writes each once: no live output and a possible pipe deadlock.
- The others each serve one domain:
  - `tddy-remote-shell` `run_to_end` + `ExecObserver`: live stderr lines only; stdout returned whole
  - `contained_shell`: process group, whole output
  - `tddy-spawn::clone_run`: live git clone progress
  - the VM bake's line callback
- Git runs through about six separate builders with different environment hardening (PR #1119): `tddy-git` `git_remote_command`, `worktree_sync::run_git`, `home_worktree::git`, `session_git_ops::Git`, `tddy-work-queue::git_ops::run_git`, `git_work::git`. Only the first applies `git.ssh_command`, and none resolves the agent the way the clone path does.
- VM `start_vm`/`stop_vm` are unary `VmManager` calls with no task and no captured output; QEMU's stderr goes to a log file through `SerialConsole::with_stderr_log`. There is no host start/stop RPC in `HostService`.
- **Today no host start/stop runs as a tddy task.**

## Exploration 5: node follow-up — tddy-task surface — 2026-12-04

**Agent**: parent Read/Grep
**Scope**: exact signatures this node extends

### Sequence

1. Read `packages/tddy-service/proto/tasks.proto` (comments stripped) — field numbers free for extension (TaskInfo 1–8, ListTasksRequest 1–2, WatchTaskRequest 1–4, TaskOutputEvent 1–4; ChannelKindProto up to PTY = 4).
2. Grep `pub fn|pub struct|pub enum|pub trait` in `packages/tddy-task/src/{task,registry}.rs` — the public API.
3. Read `task.rs:268-320` — `TaskHandle` fields and `pub(crate) fn new(id, session_id, kind, channels)`.
4. Read `registry.rs:95-175` — `spawn`, `register_terminal`, `create_terminal_task`; `TERMINAL_TASK_TTL` at `:14`.
5. Read `packages/tddy-task/Cargo.toml` — deps (tddy-fs port, avt, tokio, uuid); `regex` absent (present in Cargo.lock via other crates).

### Findings

`TaskHandle::new` is crate-private, so labels/retention/log enter through a new `spawn_with(TaskSpec)`
rather than widening `spawn`'s parameter list; production disk I/O must go through `tddy-fs`.
