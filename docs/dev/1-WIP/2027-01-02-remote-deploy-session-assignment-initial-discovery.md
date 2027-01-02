# Initial discovery — `#remote-deploy` n4 session-assignment

**Date:** 2027-01-02 · **Streak:** `#remote-deploy` · **Source investigation:** `plans/remote-expo-simulator-investigation.md`
(branch `investigate/remote-expo-simulator`, not on master) · **Re-planned:** 2027-01-02 (daemon-owned profiles)

Copied from the streak's whole-work discovery (Exploration 1–3 below). Node-specific follow-up is appended as later sections.

## Combined conclusions (after the re-plan)

- **Nothing deploys to another host today.** The iOS Simulator bridge only lists and screen-shares the booted
  simulators of the Mac that runs them. No code for Android, `adb`, Expo or Metro exists anywhere.
- **A deployment profile is a host-scoped action manifest.** tddy's session-action manifest already carries
  `command`, `input_schema`, `output_schema` and `output_path_arg` (`packages/tddy-actions/api/convert.rs:14`), and the
  action pipeline already validates output against `output_schema` (`packages/tddy-actions/src/pipeline.rs:135`).
  makers-lt adds the host-side shape: one YAML per profile on the host that runs it, with `targetDir`, `environment`
  and a `runner` (Exploration 4).
- **Reusable pieces:** `ActionService` and the `TaskRegistry` with line logs (running a profile);
  `tddy_actions_tools::template::render_argv` (command templating); the `jsonschema` 0.26 crate already in
  `Cargo.lock`; `LoopbackTunnelService` (the dev-server route); the `RemoteGitService/Serve` bidi pattern (SFTP); the
  staged-attachment chunk forwards (first transfer); `InspectorTabs` in `tddy-session-web` and `NewSessionModal` in
  `tddy-session-create-web` (assignment UI); `pending-question.json` hook records (what an orchestrator is asking).
- **New:** `tddy-deploy` (profile store, assignment store, run, transfer port) behind an `:api`; a grant store on
  host-service; profile and assignment RPCs; a profiles page and editor; a Deployments inspector tab; the deploy tool
  family and the StartSession argument; the orchestrator's elicit-first guidance; the route; SFTP; task tools for
  every session.
- **#flat-t4 overlap.** #1743 touches `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-tool-engine` and
  `tddy-daemon-rpc`; #1747 touches `tddy-daemon-rpc` (including `start_session_tool_acceptance.rs`). Every node with
  an agent tool, the StartSession argument or the orchestrator prompt waits for them. The grant store, profile
  store, profiles UI and assignment avoid those packages and start now.
- **Flat dependencies.** `tddy-deploy` is a new deep module with an `:api`; host-service and the RPC handlers name
  only `tddy-deploy/api`, and `tddy-daemon` wires the file stores. Its class is recorded in
  `tools/flat-dependencies/crates.json`.
- **Step 2b verdicts (whole work):**
  - `packages/tddy-host-service/docs/code-issues/oversized-file-host-tooling.md` (1,221 lines): nothing here grows
    it; every RPC body lives in its own `service/*.rs` file. Not claimed.
  - `docs/dev/todo/2026-08-14-no-livekit-rpc-call-has-a-client-side-deadline.md`: the route and SFTP streams bound
    their own idle time. Reference only.
  - `docs/dev/todo/2026-08-15-remote-git-repo-over-livekit-deliberate-gaps.md`: ~2.5 MiB/s over LiveKit sizes the
    transfer's expectations. Reference only.
  - `docs/dev/todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md`: grants key on session, host and
    profile, never on a peer key. Reference only.

## Exploration 1 — investigation Part 1 (what exists)

## Part 1 — what exists

### 1.1 `tddy-ios-emulator` and host screen sharing

**What it covers**

- **The binary has three modes.**
  - A `BridgeConfig` on stdin streams a simulator into LiveKit.
  - `--inspect` reports that there is no sign-in.
  - `--list-devices` prints the booted devices as JSON.

  See `packages/tddy-ios-emulator/README.md` § Modes.
- **The only `simctl` call in production code is `list devices --json`.**
  - It runs the system `/usr/bin/xcrun` with `DEVELOPER_DIR` and `SDKROOT` removed
    (`packages/tddy-ios-emulator/src/simctl.rs:131`, `:162-169`).
  - The architecture diagram leaves install and launch to the agent's shell on the same Mac:
    "agent shell ──xcrun simctl install|launch <udid>──▶ CoreSimulator"
    (`packages/tddy-ios-emulator/docs/architecture.md:11`).
- **How frames and input work.**
  - Frames are window captures through `xcap`, cropped to the device area (`architecture.md:63-72`).
  - Touch and keys reach the simulator's `dtuhidd` over XPC (`architecture.md:74-106`).
  - The window is measured once, at connect (`architecture.md:60-61`).
  - A headless or locked Mac cannot stream (`architecture.md:121`; `screen-sharing-sessions.md:564`).
- **How the Hosts screen lists simulators.**
  - `GetHostTooling` runs `tddy-ios-emulator --list-devices` and turns each booted device into a
    `HostRemoteDesktop` with `channel_id: "ios:<udid>"`, `kind: IosSimulator` and `device_id: udid`
    (`packages/tddy-host-service/src/ios_simulators.rs:35-63`).
  - It runs the binary only on macOS (`:100-118`).
  - The list is appended to the host's remote desktops (`packages/tddy-host-service/src/service/listings.rs:147`).
  - The web pulls it once per visit, addressed to the host (`packages/tddy-hosts-web/src/useHostTooling.ts:2-3`).
- **Who can view.** A bridge starts only on the Mac that runs the simulator. `AddHostTarget` refuses a
  non-loopback host, with the message "an iOS Simulator is bridged only on the Mac that runs it"
  (`packages/tddy-screen-sharing/src/screen_sharing_service/host_targets.rs:30-48`). The picture travels through
  the room, though, so **any host's web UI can watch and drive the Mac's simulator**
  (`docs/ft/web/screen-sharing-sessions.md:432-440`).
- **Product intent for deploys.** "An agent session on the same Mac installs and launches builds with plain
  `xcrun simctl`" (`screen-sharing-sessions.md:442-452`). Whether a sandboxed agent may run `simctl` is left
  undecided (`:451`).
- **A wrapper was considered and dropped.** The original changeset says: "An optional
  `tddy-tools emulator {list,boot,install,launch}` wrapper was considered and not built: plain `xcrun simctl` is
  enough". It also records "Local host only" and "`tddy-android-emulator` later behind the same trait"
  (`docs/dev/changesets/2026-11-27-ios-simulator-screen-sharing.md:33-35`, `:69-70`).

**What it lacks for this use**

- No install, launch, openurl, terminate, screenshot or log tool. The agent needs a shell on the Mac.
- Nothing an agent can call lists the simulators. `GetHostTooling` is a web and host RPC, not an exec tool.
- Peer advertisements carry no device capability, so udoo cannot tell that the Mac has simulators. The
  `DaemonAdvertisement` fields are id, label, paths, sandbox and signing key
  (`packages/tddy-daemon-livekit/src/livekit_peer_discovery/advertisement.rs:7-43`).
- The screen share is for people. An agent cannot see the stream, and nothing turns a frame into an image the
  agent can read.
- No Android bridge (`screen-sharing-sessions.md:585`).

### 1.2 Split sessions: the agent on one host, the codebase on another

**What it covers**

- **Fields.**
  - `codebase_daemon_instance_id` (`packages/tddy-service-interface/proto/session.proto:1019-1027`) is where the
    worktree lives. `daemon_instance_id` is where the agent runs (`docs/ft/daemon/remote-managed-worktree.md:16-17`).
  - It requires `managed_codebase = true` (`session.proto:971`) and `session_type = "claude-cli"`
    (`remote-managed-worktree.md:240-249`).
- **Start.** A forwards `StartSession{session_type:"workspace"}` to B and spawns the agent with no repository on
  disk, plus `TDDY_REMOTE_*` (`remote-managed-worktree.md:433-451`;
  `packages/tddy-session-split/src/split_forward_stream.rs:41`).
- **Tool routing.** Each tool call is one `StreamExecuteTool` to `daemon-{B}` (`remote-managed-worktree.md:533-540`).
  - The agent's `tddy-tools --mcp` uses `SessionToolTransport::LiveKit`
    (`packages/tddy-session-tool-client/api/mod.rs:71-82`), built by `split_remote_tool_env_from_join`
    (`packages/tddy-session-split/src/split_session.rs:195-215`).
  - A forwards it (`packages/tddy-daemon-rpc/src/exec_tool/ports.rs:76-88`;
    `packages/tddy-daemon-kernel/api/peer_calls.rs:234-251`).
  - B runs it with `run_exec_tool_locally` on the host worktree, or in a jail when the workspace is sandboxed
    (`packages/tddy-session-lifecycle/src/connection_service/local_exec_tools.rs:150-166`).
- **`Shell` on B is a plain `sh -c` in the worktree, as B's mapped OS user, with no command filter.**
  - No filter: `packages/tddy-tool-engine/src/shell_tool.rs:80-82`.
  - `sh -c`: `packages/tddy-tool-engine/src/contained_shell.rs:64-75`.
  - The command gets stdin `/dev/null`, its own process group, and no `TDDY_*` variables (`contained_shell.rs:14-16`,
    `:97-121`).
- **Long commands.** A forwarded stream is cut after 30 s with no frame (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`,
  `packages/tddy-daemon-kernel/api/peer_forwarding.rs:124`). Builds and Metro must therefore run as
  `Shell {block_until_ms: 0}` → `job_id`, then `Await` in slices (`remote-managed-worktree.md:542-547`;
  `shell_tool.rs:97-123`).
- **`ssh_config_host`** (`session.proto:1097`) is the other remote exec mode: tools run over `ssh -o BatchMode=yes`.
  It refuses background jobs ("Shell: background jobs are not supported over RemoteShell",
  `packages/tddy-tool-engine/src/shell/remote_tools.rs:248-250`), so it **cannot keep Metro running**.
- **`target`** (`session.proto:1161`, oneof ssh or coder) runs the agent on the target, with the worktree there too
  (`remote-managed-worktree.md:96-113`). That is the wrong side for a simulator.

**What it lacks for this use**

- **No images.**
  - `Read` is `fs.read_to_string` (`packages/tddy-tool-engine/src/lib.rs:219-255`), so a PNG screenshot cannot be
    read.
  - The split agent has every native filesystem and shell tool withdrawn
    (`packages/tddy-session-split/src/agent_argv.rs:126-137`), so it has no other way to see one.
- **Background output only at exit.** `ShellTaskBody` writes stdout and stderr to the job's channel after the
  command finishes (`shell_tool.rs:20-42`). A running Metro shows nothing, so its logs must be redirected to a file
  and read.
- **Background jobs are tied to the task.** The child is `kill_on_drop` in its own group (`contained_shell.rs:120-121`).
  That is good for cleanup, but Metro does not outlive the job, or a daemon restart, unless it is detached on
  purpose.
- **Environment (unverified, inferred from the code).** `sh -c` inherits the daemon's environment
  (`contained_shell.rs:108-114`), and nothing in `tddy-desktop` extends `PATH`. A Tddy Desktop launched from Finder
  probably has launchd's minimal `PATH`, so `node`, `npx`, `pod` and Homebrew tools may need absolute paths or a
  `zsh -lc` wrapper. **Check this first.**
- **Project guidance is not carried to a split agent.** The `CLAUDE.md`, `AGENTS.md` and skills of the Mac worktree
  stay on the Mac (`remote-managed-worktree.md:525-530`).
- **Trust model.** The agent holds the operator's full session token (`remote-managed-worktree.md:621-631`) and can
  "run arbitrary `Shell` in a worktree on B as B's mapped OS user" (`:645-646`). Here, B is the operator's work
  laptop.
- **Laptop availability.** If the Mac sleeps or leaves the common room, the session loses its whole codebase, not
  just the simulator.

### 1.3 Peer links, cross-host routing, tunnels and file movement

- **Transport.** Daemons join the LiveKit common room and forward tddy-rpc over the data channel
  (`docs/ft/daemon/livekit-peer-discovery.md:7`). A peer is addressed as `daemon-{id}`
  (`peer_forwarding.rs:79`).
- **Typed calls only.**
  - Daemon-to-daemon forwarding is unary plus server-stream: `PeerForwarder::call_unary` and `call_server_stream`
    (`packages/tddy-daemon-extensions/src/peer_forwarder.rs:10-32`).
  - The typed forwards (start and delete session, `StreamExecuteTool`, project mutations, staged attachments, host
    documents) are in `peer_calls.rs`.
  - **There is no bidi forward between daemons and no "run this on host X" call.** `ExecuteTool` is forwarded by
    `daemon_instance_id`, but the peer still resolves a session it owns (`ports.rs:481-497`).
- **Orchestrator reach.** A project-home orchestrator can address another host's sessions: `ReadSessionTerminal`,
  `SendSessionKeys`, … with `daemon_instance_id`
  (`packages/tddy-tool-engine/src/project_home_target_host.rs:21-66`;
  `packages/tddy-daemon-rpc/src/exec_tool/project_home_remote.rs:5-16`). So an orchestrator could type into a
  terminal session on the Mac. That route is indirect, and a session has to exist there.
- **Moving bytes.** There is one byte-upload path to a peer: staged attachments in chunks
  (`peer_calls.rs:387-419`). It could carry an `.app` or `.apk` artifact.
- **Port forwarding or tunnels.**
  - `LoopbackTunnelService.StreamBytes` exists and bridges raw TCP to `127.0.0.1:port` on a session host
    (`packages/tddy-service-interface/proto/loopback_tunnel.proto:5-8`). Its server refuses ports below 1024
    (`packages/tddy-service/src/loopback_tunnel_service.rs:36-45`).
  - **It is registered only on the tddy-coder process's room surface**
    (`packages/tddy-coder-cli/src/rpc_surfaces.rs:104-111`), and driven only by the Codex OAuth relay. On that
    relay, the operator's daemon binds `127.0.0.1:{callback_port}` and bridges to the session participant
    (`docs/ft/daemon/codex-oauth-relay.md:9`; `packages/tddy-daemon-livekit/src/oauth_loopback_tunnel.rs:96-115`).
  - **That is exactly the shape Metro needs** — the Mac's `127.0.0.1:8081` reaching the udoo session host's
    `127.0.0.1:8081` — but it is not generic.
  - The LiveKit client supports bidi (`packages/tddy-livekit/src/client.rs:261`), and the daemon already serves a
    bidi RPC: `RemoteGitService` (`packages/tddy-daemon/src/runtime/mount_entries.rs:226-242`).
  - Nothing else exists: no `ssh -L` or `-R` (`SshShell` options are in `packages/tddy-remote-shell/src/ssh.rs:74-92`),
    no socat, no `adb reverse`, no preview URLs. The only TCP forwards are QEMU `hostfwd` for local VMs and the
    sandbox's in-host CONNECT tunnel.
- **`tddy-remote-git-repo`.**
  - It is a `GIT_SSH_COMMAND` shim that carries `git-upload-pack` and `git-receive-pack` over the bidi
    `RemoteGitService/Serve` (`packages/tddy-remote-git-repo/src/lib.rs:1-7`).
  - It works in both directions: `git clone <daemon-id>:<project>` and push (`docs/ft/daemon/remote-git-repo.md:17`).
  - So the Mac can already clone and fetch a project that lives on udoo.
- **`tddy-session-sync`.**
  - It keeps a one-way mirror, daemon → local directory, of a session worktree: committed history over
    remote-git, plus uncommitted edits from the activity deltas (`packages/tddy-session-sync/src/lib.rs:1-9`).
  - Edits in the mirror are discarded (`docs/ft/daemon/session-worktree-sync.md:427`), and gitignored files never
    sync.
  - So the Mac could follow a udoo session's source live. The doc header still says "Planned" although the crate
    exists.

### 1.4 Android and `adb`

None. The only `android` hits are `target_os` cfg gates and viewport code. The ones that matter are the
out-of-scope line (`screen-sharing-sessions.md:585`) and the "later behind the same trait" note in the iOS
changeset (`2026-11-27-ios-simulator-screen-sharing.md:34`).

### 1.5 Exec tools a remote agent can run on another host

- The catalog is `Read`, `Write`, `StrReplace`, `Delete`, `Grep`, `Glob`, `Shell`, `Await`, the LSP tools and
  `SemanticSearch` (`packages/tddy-tool-engine/api/catalog.rs:16`). It is exposed as `mcp__tddy-tools__*`.
- They run **on the codebase host of the agent's own session**, and nowhere else.
  - Split: the peer daemon.
  - `ssh_config_host`: the SSH target, with no background jobs.
- No tool targets an arbitrary peer except the orchestrator-only project-home terminal and task tools.
- App-debug tools are never forwarded (`ports.rs:66-68`).
- No `tddy-tools` subcommand deals with devices (`packages/tddy-tools-cli/src/main.rs:50-155`).

**Verdict:** the pieces are there to *watch* the Mac's simulator from anywhere, and to run commands on the Mac
*if the Mac is the session's codebase host*. Nothing deploys an Expo development build to the Mac from a session
whose code lives on udoo. Nothing lets the agent see the result. Nothing touches Android.

---


## Exploration 2 — reuse map, actions and tasks, SFTP feasibility

### What this reuses, and what is new

| Need | Reuses | New |
|---|---|---|
| Host capabilities | the simulator lister (`tddy-host-service/src/ios_simulators.rs:35-118`), `GetHostTooling`'s per-host addressing (`host.proto:279-282`), `DaemonAdvertisement` (`advertisement.rs:7-43`) | a `deploy:` host-config block, an `adb devices` lister, a `ListDeployTargets` RPC, a capability summary in the advertisement |
| Approval in the UI | host prompts raised by the host that owns the resource: `StreamHostPrompts`/`AnswerHostPrompt` (`host.proto:30-44`), with `DECLINED`/`EXPIRED` resolutions (`host.proto:417-425`), pinned to the GitHub user whose call is blocked (`screen-sharing-sessions.md:489-495`); the operator's prompt store with `DeclineOperatorPrompt` (`operator_prompts.proto:20-32`) | a `HOST_PROMPT_KIND_CROSS_HOST_APPROVAL` kind, a grant store on the target host, an approval card, a Revoke action |
| SFTP over LiveKit | the `RemoteGitService/Serve` pattern: a bidi byte pipe whose first frame carries the token and a *reference, never a path* (`remote_git.proto:13-60`); the shim pattern of `tddy-remote-git-repo` (`packages/tddy-remote-git-repo/src/lib.rs:1-7`); bidi on the LiveKit client (`tddy-livekit/src/client.rs:261`) | a `RemoteSftpService/Serve` bidi service, an SFTP server rooted at a profile's staging directory, a bidi stream from a daemon to its peer (`PeerForwarder` has only unary and server-stream: `peer_forwarder.rs:10-32`) |
| Socket proxy for the Expo URL | `LoopbackTunnelService.StreamBytes` (`loopback_tunnel.proto:5-8`, server at `tddy-service/src/loopback_tunnel_service.rs:36-45`) and the OAuth relay's "operator daemon binds `127.0.0.1:P`, bridges to the session host" (`oauth_loopback_tunnel.rs:96-115`; `codex-oauth-relay.md:9`). **This is the one cross-host socket proxy that exists, and it is only wired for Codex OAuth on tddy-coder (`tddy-coder-cli/src/rpc_surfaces.rs:104-111`). A sweep of every bidi RPC in `proto/` found no other.** | serve it on the daemon; a per-profile listener on the target host instead of the OAuth-only trigger |
| Tool calls | the exec-tool family in `tddy-tool-engine`, exposed as `mcp__tddy-tools__*`; background tasks plus `Await` (`shell_tool.rs:97-123`) | the deployment tools below, and MCP image content in `tddy-tools` |


### Deployments run as tddy actions and tasks (operator direction)

A deployment is not a bespoke tool with its own job machinery. It runs as an **action**, and every action is a
**task** in the daemon's `TaskRegistry`, like every other long-running thing the daemon does. What that already
gives:

- **The spawn descriptor.** `ActionSpec` (`command`, `cwd`, `env`, channels, an optional sandbox) runs on
  `ProcessRuntime` or `PipelineRuntime` (`docs/ft/daemon/background-tasks.md:7-20`).
- **The RPC.** `actions.ActionService`: `ListActionKinds`, `StartAction` by kind with `params_json`, and
  `GetAction` (`packages/tddy-service-interface/proto/actions.proto:7-44`). The built-in kinds today are `bash`,
  `tddy-coder`, `build-action`, `session-action`, `pipeline-action`, `execute_tool` and `<agent>-cli`
  (`packages/tddy-daemon-sandbox/src/action_service.rs:61-84`).
- **The lifecycle.** `Pending → Running → Completed | Failed | Cancelled`, with cooperative `CancelTask`
  (`background-tasks.md:92-103`, `:123`).
- **A live line log.** A task spawned with `TaskSpec.with_log` keeps a `TaskLog` of **stdout / stderr / info lines
  with absolute offsets**. It is streamed while the process runs, not at exit (`LoggedProcess`,
  `background-tasks.md:116-121`). It is read with `ReadTaskOutput`, searched with `GrepTaskOutput` and followed
  with `WatchTask.from_offset`.
- **Stdin.** `SendInput` writes to an input-capable channel (`background-tasks.md:289`).
- **Cross-host addressing.** Every task RPC carries `daemon_instance_id`. `CancelTask` is forwarded to a peer, and
  the orchestrator task tools forward the whole call to the named daemon (`background-tasks.md:293-298`, `:334-336`).
- **A UI.** Tasks appear in the web's task list.

**The deploy pipeline as actions.** Each deploy kind has three parts:

1. **`deploy` — a new built-in action kind on the session host** (udoo).
   - Started with `StartAction{kind:"deploy", params_json:{profile_id, artifact_path?}}`.
   - Its `PipelineRuntime` stages are:
     1. **grant check**: the target host raises the approval prompt if there is no grant, and the task stays
        `Running` with an info line saying it is "awaiting approval on LT-…";
     2. **transfer**: the SFTP-over-LiveKit client in the daemon;
     3. **activate**: a forwarded `StartAction` on the target, followed through to its end.
   - The task's log carries each stage's info lines, and the activation task's output is relayed into it, so one
     task id tells the whole story.
2. **Activation actions on the target host** (the Mac). Host-declared action kinds such as
   `ios-simulator-install-launch`, `android-install-launch` and, later, `directory-activate`. Each is a **fixed
   argv template** with an `input_schema`:
   - iOS: `xcrun simctl install {udid} {app}` → `terminate` and `launch {app_id}` → `openurl {udid} {dev_url}`.
   - Android: `adb -s {serial} install -r {apk}` → `reverse tcp:{port} tcp:{port}` → `am start -d {dev_url}`.

   Parameters come only from the profile and the staged artifact. The argv is rendered through the existing
   declared-tool templating (`tddy_actions_tools::template::render_argv`, `packages/tddy-actions/docs/declared-tools.md`).
   Session manifests today have no templating ("no templating from JSON yet", `docs/ft/coder/session-actions.md:35`),
   so this reuses the declared-tool grammar instead of adding a second one. Each activation is a task **on the Mac**,
   listed in the Mac's `ListTasks`, cancellable there, and linked from the deploy task (`{daemon_instance_id, task_id}`).
3. **`dev-server-route` — also a task, on the target host.** The socket proxy's listener is a long-running action:
   - Its log records connections and bytes.
   - `CancelTask` closes the route.
   - It ends with the session or with a revoked grant.

**What runs on the session host also runs as tasks.** Metro (`npx expo start …`) and native builds (`./gradlew
assembleDebug`) are started as action tasks with a line log, rather than as a background `Shell` whose output
arrives at exit (`shell_tool.rs:20-42`). The agent therefore reads Metro's errors while Metro runs.

**Device logs are tasks on the target.** `ios-simulator-log-stream` (`xcrun simctl spawn {udid} log stream
--predicate 'process == "{process}"'`) and `android-logcat` (`adb -s {serial} logcat --pid=$(pidof {app_id})`, or
`-s ReactNativeJS:V`) are host-declared activation-style actions. Their log is queried like any other task's.

### Back channel: stdin, stdout, stderr and logs through tools (operator direction)

The coding agent reads and queries every deployment-related process through **one set of task tools**, whichever
host the task runs on:

| Tool | Does | Exists today? |
|---|---|---|
| `ListTasks {kind_prefix?, session_id?, states?, daemon_instance_id?}` | the deploy, activation, route, Metro and log tasks this session owns | ✅ but **project-home only** (`packages/tddy-tool-engine/src/task_tools.rs:1-4`) |
| `ReadTaskOutput {task_id, tail? \| from_offset+limit, stream?: stdout\|stderr\|info, daemon_instance_id?}` | a window of the line log; the stream filter is new | ✅ project-home only; stream filter ❌ |
| `GrepTaskOutput {task_id, pattern, context_lines?, …, daemon_instance_id?}` | query the log, e.g. `RedBox\|Unhandled\|FATAL EXCEPTION` | ✅ project-home only |
| `WaitForTask {task_id, timeout_ms?, tail?, daemon_instance_id?}` | block until the task ends or the timeout passes, with the last lines | ✅ project-home only |
| `CancelTask {task_id, daemon_instance_id?}` | stop a deploy, or close a route, Metro or a log stream | ✅ project-home only |
| `SendTaskInput {task_id, data, eof?, daemon_instance_id?}` | stdin: answer a prompt, or press `r` in the Expo CLI to reload | ❌ new tool over the existing `SendInput` RPC |

What has to change:

- **Scope.** These tools become available to **every session for its own tasks**, not only to project-home
  sessions. The scope rule is the one that exists: "a session sees the tasks it started, the tasks of its child
  sessions …" (`background-tasks.md:329-332`). A deploy's activation and route tasks on the Mac carry the
  *requesting* session id, so they pass that rule on the Mac when the call is forwarded.
- **Cross-host reads.** The tool layer already forwards a call with `daemon_instance_id` whole to the peer
  (`background-tasks.md:334-336`). `WatchTask` streaming across daemons is the known gap (`:426`), and the tools
  above don't need it: they are unary windows by offset.
- **Stdin.** It is opened only on tasks whose action declares an input channel (Metro; a deploy waiting on a
  question). It is never opened on activation argv.
- **Logs stay text; screenshots are separate.** A screenshot is not a log. `CaptureDeployTarget` stays a tool that
  runs a capture action on the target and returns **MCP image content** (pulled back over SFTP).


#### Does SFTP work over a custom LiveKit connection? Yes.

- **SFTP doesn't depend on SSH.** The SSH File Transfer Protocol (v3, the version OpenSSH speaks) is a
  length-prefixed request/response packet protocol. SSH only supplies the byte channel it runs in.
  - Both ends need a **reliable, ordered, 8-bit-clean, bidirectional byte stream**, and nothing else.
  - The packet framing is inside the stream, so how the transport chunks the bytes doesn't matter.
- **The repo already carries a binary protocol this way.** `RemoteGitService/Serve` carries git's pack protocol,
  which is just as binary, over a LiveKit bidi stream:
  - an 8-bit-clean stdin/stdout, a separate stderr, an exit code (`remote_git.proto:9-19`);
  - stdin frames of at most 32 KiB (`packages/tddy-remote-git-repo/src/relay.rs:25`);
  - payloads chunked under `MAX_CHUNK_FRAME_BYTES` (`packages/tddy-livekit/src/chunking.rs:57-67`);
  - a 600 s silence deadline, so a daemon that leaves never hangs the client (`relay.rs:28-33`).

  `RemoteSftpService/Serve` would be the same pipe carrying SFTP packets instead of pack data.
- **Stock clients work through a shim.** OpenSSH's `sftp -D <command>` "connect[s] directly to a local sftp server
  (rather than via ssh)", speaking SFTP over that command's stdio (checked in `man sftp` on this Mac). So
  `sftp -D "tddy-remote-sftp LT-R1VXTH2V6H:<profile>"` works once the shim relays stdio over the bidi stream, the way
  `tddy-remote-git-repo` relays git. This is simpler than `sftp -S`, which would have to parse ssh arguments. `scp`
  doesn't offer `-D`, so it isn't covered.
- **The server end, either way.**
  - **(a) Stock OpenSSH `sftp-server`.** It is present at `/usr/libexec/sftp-server` on this Mac, and is usually at
    `/usr/lib/openssh/sftp-server` on Debian or Ubuntu. The daemon spawns it with stdio bridged to the stream,
    exactly as it spawns `git-upload-pack`.
    - No new dependency.
    - But it can reach everything the OS user can. `-d` only sets the starting directory.
    - Confinement would have to come from running it as a **sandboxed action** (`ActionSpec.sandbox`). That
      confines the filesystem on macOS (Seatbelt), but **not on Linux**, where the jail is cgroups and "shares the
      host filesystem root" (`docs/ft/daemon/remote-managed-worktree.md:149-154`). A server-code deploy to a Linux
      host would therefore be unconfined.
  - **(b) An in-process server over the same stream, rooted at the profile's staging directory.** The same
    containment on every OS. It needs an SFTP server library: a new dependency, D1. The Rust `russh-sftp` crate is
    written over generic async read/write streams, as far as I know; confirm that when the dependency is approved.
  - Either way, the **client** inside the `deploy` action is a library over the stream: the daemon doesn't run the
    `sftp` binary.
- **What has to be built on the transport side.**
  - Today a bidi stream is opened only by a CLI client that joins the room as its own participant (`remote-git-<uuid>`).
  - Daemon-to-daemon forwarding has unary and server-stream only (`peer_forwarder.rs:10-32`), so PR 6 adds a bidi
    `PeerForwarder` call.
  - It needs a keepalive or a close-after-transfer rule, because a forwarded stream is cut after 30 s with no frame
    (`peer_forwarding.rs:124`), and an SFTP session is legitimately idle between operations.
- **Throughput.** It runs over LiveKit reliable data channels through the SFTP server on udoo. An APK of tens of MB
  is fine. Big server-code trees suit the SFTP client's pipelined requests; measure them in PR 6.


## Exploration 3 — #flat-t4 open PRs by package (2027-01-02)

| PR | Packages | Streak nodes in the same seam |
|---|---|---|
| #1732 → #1738 → 85c-1 → #1743 | tool-engine, daemon-rpc, session-lifecycle, agent-launch, tools/flat-dependencies | every node that adds a tool, and task-back-channel |
| #1739 | daemon-rpc, agent-launch, coder | the same seam |
| #1740 | host-service, tddy-tools, daemon-rpc, agent-launch | targets, approval, capture |
| #1728 | tddy-service, tddy-daemon, session-lifecycle | route (`LoopbackTunnelService`) |


> Explorations 1–3 were recorded for the first plan (agent-created profiles, cross-host approval prompts, host
> target kinds). Their facts about what exists still hold; their conclusions about approval prompts, the `deploy:`
> config block and `ListDeployTargets` were superseded by the re-plan below.

## Exploration 4 — the re-plan: makers-lt's deployment profiles and tddy's action manifests (2027-01-02)

**makers-lt** (`~/Code/makers-lt`, read-only, operator pointer):

- **Where profiles live:** on the host that runs them, one YAML per name: `~/.maker-build/profiles/<name>.yaml`
  (`maker-build/maker-build/src/deployment/deploy.ts:164`, `resolveProfilePath`). Secrets stay on that host, never in
  git (`docs/ft/maker-build/remote-deployment.md` § Developer Experience: "Profiles stored on remote host").
- **The model** (`maker-build/maker-build/src/deployment/deployer.ts:12`, `DeploymentProfile`):
  `{targetDir, environment: Record<string,string>, runner: {type: "systemd" | "docker" | "script", config?}}`.
- **Runner config:** `script` — `execStart`, `args`, `workingDirectory`, `timeout`, `background`
  (`script-deployer.ts:42-47`); `systemd` — `execStart`, `user`, `group`, `restart`, `restartSec`, `after`, `wants`,
  `wantedBy`, `enableOnBoot` (`systemd-service-deployer.ts:55-68`, `:161`); `docker` — `imageName`, `containerName`,
  `ports`, `volumes`, `environment` (`docker-image-deployer.ts`).
- **The flow:** load the profile from the host → rsync the build and workspace deps into `targetDir` → write `.env`
  from `environment` → start the runner → `--follow` streams systemd logs (`deploy.ts`, `remote-deployment.md`
  § Architecture).
- **No JSON Schema** for inputs or outputs, and **no assignment**: the CLI names the profile and the host
  (`maker-run build.js deploy <target> --profile <p> --host <h>`).

**What the design takes from it:** the profile lives on and is owned by the host that runs it, as a file the
operator can edit; `target_dir` plus `environment` is the server-code-to-a-directory case; runners `script`
(one-shot or background) and `service`; secrets stay in the host's profile.

**What tddy adds:** the JSON Schemas (from the session-action manifest), templated argv (`render_argv`), the run
as a tddy action task, assignment to a session with a grant on the profile's host, and the startup output
(`$TDDY_DEPLOY_OUTPUT`) that a long-running runner reports before it exits.

## Exploration 5 — node n4 follow-up

Packages: tddy-deploy, tddy-service-interface, tddy-host-service, tddy-session-web, tddy-session-create-web, tddy-client-web. Gate: **Pass 2 may start now** (orchestrator, 2027-01-02): no agent tool and no session-start path, so no #flat-t4 gate. To be re-checked at its pass 2 against #1743's file list (the session-start path is avoided by design).
