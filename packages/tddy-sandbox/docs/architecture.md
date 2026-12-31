# tddy-sandbox architecture

Platform-agnostic sandbox abstraction for confined agent sessions.

## Crates

The crate is five parts. The deep module `tddy-sandbox` decides what a jail may reach and launches
the platform runner; its values and its pure rules are parts beside it, both re-exported at the
crate root (and through the interface), so `tddy_sandbox::…` paths reach them. The host effects a
caller needs are ports in a contract part, with one fixture for tests.

| Crate | Class | Role |
|-------|------|------|
| `tddy-sandbox/api` (`tddy_sandbox_api`) | `:api` | The interface: the plan and spec values a caller assembles a jail from (`SandboxBuilder`, `SandboxPlan`, `SandboxSpec`, the mount/read/copy/symlink/secret/policy/network/limits sub-specs), the egress policy (`network.rs`), `SandboxError`, the log-name constants — and the values and pure rules of `tddy-sandbox-rules` re-exported, so a caller that may not depend on the implementation reaches everything from one crate. Values and pure rules only: no I/O, no spawn, no deep-module edge. |
| `tddy-sandbox/contract` | `contract` | The host-effect ports: `PlanMaterializer` (copies, symlinks, secrets), `ExecReadProbe`, `ContextDirBuilder`, `ContextTree`, the `SandboxPorts` handle that carries them and the copy, symlink and secret values they name. Re-exported by the `:api`. |
| `tddy-sandbox/testing` | `library_for_tests` | `a_sandbox_ports()`, the fixture over the ports for suites that may not depend on the implementation. An operation it does not answer panics, naming the operation. |
| `tddy-sandbox-rules` | `library` | The rules: the context glob and path matching, the context manifest and its diff, the link rules, the managed-codebase preamble, the read baseline (`system_baseline_reads`, `ReadSpec`), `sha256_hex`, `egress_log_path`, `session_id_from(lookup)`, the runner env a spawner assembles (`process_jail_env`, `scratch_runner_env`), the egress log's appending and reading (`append_line_on`, `format_egress_logs_on`, through the filesystem port), and `SandboxHandle` (it owns the `std::process::Child`; the deep module's spawn code wraps and drives it). File I/O only through the filesystem port, and no jail decision. |
| `tddy-sandbox` | `deep_module` | `SandboxContextDir`, the context-dir I/O, `SandboxEffects` (the implementation of the ports), the spec validation and the socket-path lookup (`short_ipc_socket_path_on`), the spawn facade |
| `tddy-sandbox-runner/api` (`tddy_sandbox_runner_api`) | `:api` | What a host names to drive a jail: `SessionChannelClient`, `HostToolHandler`, `HostRpcHandler`, `HostRelayConfig`, `HostTerminalEvent`, the egress guard, and the `HostRelay` port (dial the runner, drive the relay). |
| `tddy-sandbox-runner` | Platform-agnostic in-jail runner (gRPC `SessionChannel` server + `claude` PTY + `HTTPS_PROXY` CONNECT egress shim) the runner's session id (`session_id_from_env`), **and** the host-side relay (`run_host_relay`, `run_host_relay_with_in_jail_tools`), and `RunnerHostRelay`, its implementation of the `HostRelay` port. Ships the `tddy-sandbox-runner` binary, which serves either an agent or — under `--workspace-tools` — a checkout with no agent in the jail at all. |
| `tddy-sandbox-darwin` | macOS Seatbelt: SBPL template render + `sandbox-exec` spawn |
| `tddy-sandbox-cgroups` | Linux rootless jail: unprivileged user namespace + network namespace (loopback-only) + private mount namespace + cgroup v2 limits |

The ports are injected by the wiring crates (`tddy-daemon`, `tddy-sandbox-app`, `tddy-tools-cli`),
which construct `SandboxEffects`; a deep module takes `SandboxPorts` and never names the
implementation. Suites that assert the real context walk or a real jail live in wiring-tests
packages (`tddy-sandbox-darwin`, `tddy-session-files`, `tddy-session-split` and `tddy-daemon-rpc`,
each under `whole/wiring-tests`).

## Platform spawn

Each platform crate exposes `spawn(SandboxSpec) -> Result<SandboxHandle, SandboxError>`; the daemon's
`spawn_sandbox_runner` dispatches by target OS (macOS → `tddy-sandbox-darwin`, Linux →
`tddy-sandbox-cgroups`, else `Unsupported`). The **runner** itself (`tddy-sandbox-runner`) is shared:
both backends launch the same `tddy-sandbox-runner` binary inside their jail, and tests run it
in-process. The **host-side relay** (`run_host_relay`, parameterized by a `HostToolHandler`) is the
single implementation consumed by the daemon (real `tool_engine` exec), the standalone app, and tests
(stub handler). A library that may not depend on the runner is handed a `HostRelay`: `tddy-daemon-sandbox` reads it from the slot the daemon fills with `install_host_relay` (reaching a jail before that fails with `NoHostRelay`), and `tddy-sandbox-qemu` takes it as a parameter from its `whole/` binary. The bridge runs a jailed session's tool calls through the `ExecTools` port (`tddy-tool-engine`'s api), filled the same way with `install_exec_tools`; a dial without it fails with `NoExecTools`. Building a hermetic action jails a command without the relay. The relay answers `HostPoll`, relays CONNECT tunnels (host owns the outbound socket; TLS
stays end-to-end), and forwards PTY output.

**Session-end signaling:** when the jailed PTY command exits, the runner records the exit code but
never pushes `SessionEnded` immediately on the raw outbound stream — it is always deferred to the next
`HostPoll` reply, after any queued `terminal_backlog` has been drained. The host-side reader processes
frames strictly in order and stops as soon as it sees `SessionEnded`, so delivering it ahead of
still-queued terminal output would drop the tail of the PTY's output and, if no `HostPoll` had arrived
yet, could stall the sandboxed process waiting on a stream that never closes.

**Attach acknowledgement:** the host relay (`run_host_relay_inner`) treats the channel as attached
on the first frame the jail sends, and gives up after ten seconds. A jail with nothing to say —
`--workspace-tools` spawns no PTY — therefore looked exactly like a channel that never attached. The
runner now answers a host's `SubscribeTerminal` for its session with one empty `TerminalOutput` frame
on the main terminal (`SandboxSessionRelay::acknowledge_attach`, on both the tonic and the stdio
`SessionChannel`). The host ignores empty chunks, so a PTY jail's output is unchanged.

**Channel release:** both halves of a finished `SessionChannel` let go of it, so a runner exits once
its PTY command has.

- **Host side.** The relay's reader answers tool, egress and RPC requests and opens tunnels over the
  host's sender, but holds it only as a `WeakSender`. It upgrades it per answer (`send_if_open`), and
  does nothing once every strong sender is gone. A strong clone there kept the host's half of the
  stream open forever: the reader ends only when the stream does.
- **Jail side.** The runner keeps a clone of the response-stream sender so tunnel frames can bypass the
  poll cadence. When the host closes its half, `SandboxSessionRelay::release_outbound` drops that clone,
  compared by channel so a newer attach is never torn down by an older stream ending. Without it the
  response stream, and the server's graceful shutdown with it, never ended.

These three relay defects (the missing acknowledgement and the two held senders) predate the
`#provider-route` stack. They came in with the stdio transport (#481), and were fixed in #670
(`#provider-route` 9/9) at the developer's request, because the jail acceptance suites that node adds
could not finish without them.

**No agent modes.** The runner execs an `--exec-plan`, runs a confined action (`--pty-command`), or
serves `--workspace-tools`, and refuses anything else (`nothing to run`). It has no agent flag:
`--agent-kind`, `--claude-binary`, `--agent-binary`, `--claude-arg`, `--agent-arg`,
`--permission-mode`, `--dangerously-skip-permissions`, `--resume`, `--append-system-prompt-file` and
`--mcp-log-level` are rejected by the parser (`runner_cli_surface.rs`). Every coding agent, Claude
Code, Cursor, OpenCode and Muse included, is a tool plan its launcher renders from the agent's spec
(`tddy-coding-agent-specs`). A provider route's secrets reach the child through the
`TDDY_SECRET_<NAME>` files, and its files are written owner-only into the scratch
(`tddy-sandbox-recipes`, `route_files.rs`). The runner has no `--model` flag: the
parser refuses one, since what a confined agent runs on is its exec plan's argv.

**Shutdown.** A jail that runs one process (an exec plan or a confined action) shuts its server down
about 300 ms after that process exits. The exit wait runs on a detached thread, not on a
`spawn_blocking` task: the runtime waits for its blocking tasks when it shuts down. So a server that
returned first (an stdio host going away, or the runner's task being dropped) would otherwise keep
the runner alive and the PTY open while the process kept running.

### Control-channel transport

**stdio is the transport for the daemon's real sandboxed-session lifecycle** (macOS proven
end-to-end through a real Seatbelt jail; Linux piping added in `tddy-sandbox-cgroups::spawn_plan`
but not runtime-verified — no Linux dev box). `--stdio` serves `SandboxService`
(`Echo`/`EchoStream`/`SessionChannel`) over the jailed process's own piped stdin/stdout instead of
a gRPC socket, via `tddy-rpc`/`tddy-stdio`. `tddy_sandbox_darwin::spawn_plan` and
`tddy_sandbox_cgroups::spawn_plan` both pipe stdin/stdout (instead of redirecting stdout to an
egress log, on macOS) when the plan is marked `SandboxPlan.stdio`. The backends read the transport
from the plan, never from the runner's argv; `SandboxHandle::take_stdio()`
exposes the piped (blocking) `std::process::ChildStdin`/`ChildStdout`;
`tddy_daemon::sandbox_session::bridge_sandbox_stdio` converts them to async via
`tokio::net::unix::pipe` and hosts an `RpcService` endpoint over them. `run_host_relay` is
transport-agnostic via the `SessionChannelClient` trait (implemented for both the tonic
`SandboxClient` and `StdioSandboxClient`) — its actual relay logic (PTY/tool/tunnel/egress)
needed no changes, since it only ever touches plain `SessionFrame` structs, the same Rust type on
both transports (`sandbox.proto`'s message types are `extern_path`-unified across the tonic and
RpcService codegen passes). `connection_service.rs`'s spawn/dial orchestration and
`sandbox_session::dial_and_bridge` dial exclusively over stdio now — the
`--grpc-socket`/`--grpc-listen-port`/`--grpc-uds` flags and the port/ready-marker handshake for
this call site were deleted outright (no dual-path fallback, per this repo's convention).

`tddy-daemon-sandbox/whole/wiring-tests`'s `sandbox_session_stdio_acceptance` drives this path through a real Seatbelt
jail. Its fake agent is a script that ignores its argv and runs `exec /bin/sleep 600`. Plain
`/bin/sleep` handed claude's argv rejected it and exited at once, and the host stops collecting frames
after `SessionEnded`, so the tool call the test makes never came back. The jail's process group is
terminated when the test ends, on a failure as much as on a pass, so no runner outlives it.
`tddy-daemon-rpc/whole/wiring-tests`'s `in_jail_conversation_acceptance` uses the same script,
through an exec plan, and arms the same guard right after the spawn (the suite lives in the wiring
tests because it needs the sandbox implementation, which `tddy-daemon-rpc` itself may not depend
on).

The sandbox-runner's own tonic gRPC server is retained as an independent transport (unaffected by
the above) for `tddy-sandbox-app`'s standalone demo path and `sandbox_action.rs`'s separate
generic-action-execution flow:

| Platform | gRPC `SessionChannel` transport (`tddy-sandbox-app`, `sandbox_action.rs`) |
|----------|----------------------------------|
| macOS | loopback **TCP** (port written to the ready marker; Seatbelt allows loopback) |
| Linux | **AF_UNIX** (`--grpc-uds`, `connect_sandbox_client_uds`) on a shared-filesystem path — survives the jail's network namespace, where loopback TCP cannot |

### Linux cgroups jail

`tddy-sandbox-cgroups::spawn` confines the runner via `Command::pre_exec`: `unshare(CLONE_NEWUSER)`
with the caller mapped to root-in-ns, then `NEWNS | NEWNET`, a private root mount, and `lo` brought up
(no other interfaces → no direct egress, so outbound must use the in-jail `HTTPS_PROXY`). The process
is placed in a cgroup v2 scope with memory/CPU/pids limits. It **fails fast** with
`SandboxError::Unsupported` when unprivileged user namespaces are unavailable or the cgroup v2 subtree
isn't writable — never a silent unconfined fallback.

The production daemon runs as an **unprivileged systemd service** (`User=tddy`) with two grants that
`./install` provisions:

- **`Delegate=yes`** — hands the service a writable cgroup v2 subtree. The backend derives the
  delegated base from `/proc/self/cgroup` at runtime (config-overridable via `sandbox_cgroup:`; never
  hardcoded), relocates the daemon's own process into a `supervisor` leaf to satisfy cgroup v2's
  no-internal-processes rule, enables `memory cpu pids` in the base's `subtree_control`, then creates
  per-session `tddy-<name>-<seq>.scope` children.
- **An AppArmor profile** granting the daemon binary unprivileged user namespaces. On Ubuntu 24.04
  `apparmor_restrict_unprivileged_userns=1` gates the userns *mapping* writes (not `unshare` itself),
  so the precondition check is a **functional probe** — it forks a child that performs the real
  `unshare` + uid/gid mapping and reports success — rather than a sysctl read, which cannot see a
  per-binary grant. (Running as root also works and short-circuits both requirements.)

*(Follow-ups: per-session teardown (`rmdir`) of the empty `tddy-<name>-<seq>.scope` dir on session
end; `pivot_root` read-only-root filesystem write-confinement. The network-namespace egress guarantee
and cgroup limits are in place.)*

### Standalone `tddy-sandbox-app` on Linux (daemon-assisted)

The standalone launcher spawns the jail in-process only on macOS (Seatbelt). On Linux an unprivileged
app cannot place its own child in a limited cgroup scope (cgroup v2 **delegation containment** — the
common ancestor of its shell scope and any writable delegated subtree is the root cgroup, which it
can't write). So on Linux `tddy-sandbox-app` **delegates to a running `tddy-daemon`**: it connects the
daemon's Unix socket over tonic gRPC, `MintLocalToken` (SO_PEERCRED peer-trust — the peer uid's mapped
os_user → a signed access token), `StartSession` carrying its `repo_path`/`model`/`permission_mode`/
`codebase_mode`/`claude_args`, and PTY-proxies the session over `StreamSessionTerminalIO`. The daemon
serves `ConnectionService` over the UDS via a hand-written tonic adapter over the existing impl,
alongside its HTTP/LiveKit transports; `repo_path` is used directly as the worktree and is never
daemon-removed (`.worktrees` guard).

> **Status — unverified (draft PR #291, stacked on the unprivileged-cgroups work):** this Linux path
> is implemented and unit/transport-integration-tested, but has **not** been run end-to-end (no
> automated test drives a live daemon; the on-host run also depends on the daemon's own cgroups
> sandbox, which has open issues), and the macOS build was not re-verified after the `#[cfg]` split.

### The `--workspace-tools` jail: a checkout with no agent in it

`tddy-sandbox-runner --workspace-tools <worktree>` serves tool calls against the checkout mounted
inside the jail and hosts no agent: no PTY, no in-jail `tddy-tools --mcp`, and nothing calling back
out over the tool-IPC socket. The host asks with `in_jail_tool_request` and the runner answers
`in_jail_tool_response` — the mirror of the `tool_request`/`tool_response` pair an in-jail agent uses
to reach the host. Because that answer carries no request id, **exactly one call is outstanding at a
time**; `InJailToolDispatcher` on the host relay holds that discipline, bounded by
`IN_JAIL_TOOL_TIMEOUT`, and a channel that misses an answer is declared lost rather than left to
misattribute a late one to the next caller.

Two callers drive this jail, and they ask for different shapes of it:

| Caller | Transport | Egress |
|--------|-----------|--------|
| `tddy-daemon`, for a sandboxed `workspace` session | `--stdio` (the daemon pipes the process) | none — a jail holding only a checkout needs no network |
| `tddy-sandbox-app`, for `--codebase-mode sandboxed` | `--grpc-listen-port` (loopback, the transport it drives every jail over) | `--egress-shim-port`, because this jail also runs the build |

The egress shim exists exactly when `--egress-shim-port` asks for one, and its proxy environment
reaches the tool engine's subprocesses, which is what lets a jailed `cargo` or `bun` fetch through
the host's CONNECT relay with TLS still end-to-end.

### The `--exec-plan` jail: a process the runner knows nothing about

`tddy-sandbox-runner --exec-plan <file>` runs one process the host rendered: the file is an
`ExecPlan { argv, env, files, egress_shim }`, a value of the runner's `:api`
(`tddy-sandbox-runner/api`; a launcher names it without linking the runner), written by the
daemon's jail launcher at `<session>/sandbox/exec-plan.json`. Boot, the `SessionChannel` server, the
egress shim and the in-jail tool-IPC server are the runner's shared body (`run_sandbox_runner_inner`);
what the plan decides is the PTY:

- the plan's `files` are written at their jail paths, creating parent directories;
- the child's environment is replaced, not inherited: the runner's own minus every `TDDY_SANDBOX_*`
  control variable, plus the plan's `env` with each `TDDY_SECRET_<NAME>` resolved to `<NAME>` and its
  file unlinked (`resolve_secret_envs`), plus — when `egress_shim` is
  set and the policy started a shim — `HTTPS_PROXY` / `HTTP_PROXY` in both casings with `NO_PROXY`
  bypassing loopback (`child_env` in the runner's `src/exec_plan.rs`);
- the jail shuts down shortly after that one process exits, as the confined-action mode does.

`--exec-plan` conflicts with `--workspace-tools`. An empty `argv` or an unreadable plan fails the
boot through the failure marker. Product contract:
[Sandbox builder § Jail sections](../../../docs/ft/coder/sandbox-builder.md#jail-sections).

### Codebase modes: which side of the jail the agent is on

`tddy-sandbox-app` places the agent and the checkout independently:

| `--codebase-mode` | Agent | Checkout | What the jail confines |
|---|---|---|---|
| `mounted` | jail | jail, mounted read-write | the agent, and the code with it |
| `managed` | jail | host, never mounted | the agent; the code is reached by host-relayed `mcp__tddy-tools__*` |
| `sandboxed` | **host**, unconfined | **jail**, mounted read-write | the codebase and every build, test and tool call against it |

`sandboxed` is the inversion: the agent runs as an ordinary host process with the real terminal and
the user's own `~/.claude`, keeps the `mcp__tddy-tools__*` surface and loses every native filesystem
and shell tool, and each call is dispatched *into* the jail over a Unix socket the app serves.
Product behaviour is [sandboxed-codebase-mode.md](../../../docs/ft/coder/sandboxed-codebase-mode.md).

## SandboxSpec

| Field | Purpose |
|-------|---------|
| `project_root` | Read-only context dir inside the jail |
| `scratch_dir` | Writable per-session scratch (`.work/`) |
| `egress_dir` | Logs, spawn manifest, diagnostics |
| `allow_read_paths` | Extra toolchain paths for SBPL read allow-list |
| `command` | argv for the jailed process (typically `tddy-tools sandbox-runner …`) |
| `env` | Clean environment (`HOME`/`TMPDIR` redirected into scratch) |
| `profile_path` | Rendered SBPL file path |
| `loopback_allow_ports` | Loopback TCP ports allowed in SBPL (gRPC + egress shim) |
| `ipc_socket` | Short out-of-tree AF_UNIX path for tool IPC: the `:api`'s pure `SandboxSpec::short_ipc_socket_path(temp_dir_lookup, session_id)` is `<canonical temp dir>/tddy-<FNV-1a 64 of the whole session id, 16 hex digits>-<daemon pid>.sock` — the whole id, since a UUIDv7's leading characters are its millisecond timestamp and two sessions started together share them; fixed-length, so any session id stays under macOS's 104-byte `sun_path`. The deep module's `short_ipc_socket_path_on(fs, session_id)` is the lookup resolved through the filesystem port (canonicalize, falling back to the raw temp dir as before). |

## Sandbox builder (explicit plan)

`SandboxBuilder` assembles a `SandboxPlan` — an explicit, auditable description of everything a jail
may touch. **Nothing is read, copied, symlinked, mounted, or exposed unless a caller names it**:
`build()` is pure (no filesystem access, no subprocess detection) and carries no implicit defaults.
`SandboxPlan` composes the legacy `SandboxSpec` (so spec-only code keeps working) plus typed
allow-lists:

| Sub-spec | Meaning |
|----------|---------|
| `ReadSpec { host, jail, kind, exec, reason }` | A read grant. `kind` is `Subpath`/`Literal`/`Regex`/`Metadata` (SBPL needs a regex rule for `/dev/ttys[0-9]+`). macOS → SBPL `file-read*` rule; Linux → read-only bind mount. `Metadata` is the exception on both: it grants *lookup* rather than reading — what resolving a path through a directory needs, without `file-read*`'s power to list what is in it — so macOS renders it into a separate `(allow file-read-metadata …)` block and Linux maps it to no bind mount at all, a read-only bind being strictly wider than asked. |
| `MountSpec { host, jail, writable }` | A host directory made available in the jail. macOS grants read (+write+exec when `writable`) at the real path (no remap); Linux bind-mounts it (rw when `writable`). |
| `CopySpec { src, dest, optional, mode }` | A file copied into the writable jail tree before spawn. |
| `SymlinkSpec { link, target }` | A symlink created inside the jail tree. |
| `SecretSpec { env_name, source }` | Out-of-band secret: written to a `0600` `scratch/.secrets/<NAME>` file referenced by `TDDY_SECRET_<NAME>`; the value never enters the broad env or `sandbox-exec` argv. The runner reads it and sets it on the confined child only, then unlinks. `SandboxBuilder::secret` adds one before `build()`; `SandboxPlan::add_secret` adds one to a plan assembled before its secrets were known (a tool jail, whose secrets come from the tool's definition). |
| `PolicySpec` | dynamic-code-generation, process-fork, mach-lookup, sysctl-read, pseudo-tty, `process-exec*` paths. |
| `NetworkSpec { loopback_allow_ports, allow_oauth_inbound }` | Loopback TCP allows; `allow_oauth_inbound` permits the ephemeral OAuth callback listener. |
| `ResourceLimits` | cgroup v2 memory/cpu/pids (Linux). |
| `context_dir: Option<PathBuf>` | The directory inside the writable tree that holds the confined process's guidance files and stays read-only to it. Seatbelt emits the write deny for it; the cgroups backend carries the field and adds no bind (`docs/dev/todo/2026-11-03-cgroups-has-no-context-dir-carve-out.md`). Set with `SandboxBuilder::context_dir`. No backend reads `--context-dir` out of the command. |
| `stdio: bool` | The confined process speaks RPC over its stdin/stdout, so both are piped back to the caller (`SandboxHandle::take_stdio`). Set with `SandboxBuilder::stdio`. No backend sniffs `--stdio` from the command. |

**Strict reads (macOS):** `render_plan(fs, &SandboxPlan)` emits an explicit read allow-list (always
including the `(literal "/")` dyld-cache root) and **no blanket `(allow file-read*)`**. The audited
read set lives in one place — `tddy-sandbox-rules`'s `system_baseline_reads` plus
`tddy-sandbox`'s `exec_reads` (which folds in toolchain dirs and the binary's `otool -L` deps).
Materialization of copies, symlinks, and secrets is shared (`materialize.rs`). Backends consume the
plan via `tddy_sandbox_darwin::{render_plan, spawn_plan}` and
`tddy_sandbox_cgroups::{plan_to_bind_mounts, spawn_plan}`; the daemon's `build_sandbox_plan` builds
it from a generic recipe, the tool definition's jail grants and the per-spawn `mounts`. The macOS
`render_plan` and `spawn_plan` take the filesystem port (`tddy_fs_contract::Fs`) from their caller.

**Env:** `default_runner_env` (shared) produces the clean runner env (`HOME`/`TMPDIR`/`PATH`/… plus
`CLAUDE_CODE_TMPDIR` so Claude's `/tmp/claude-$UID` runtime dir lands in writable scratch).

## Context dir

`SandboxContextDir` copies the target repo's **agent configuration** into a tree the jailed agent reads as its working directory, and **prepends** `MANAGED_CODEBASE_PREAMBLE` (same "Managed Codebase" notice as managed-codebase mode) to `CLAUDE.md` and `AGENTS.md`. In managed-codebase mode the host worktree is reached only via MCP tools — optionally with one or more [specialized agents](../../../docs/ft/coder/specialized-subagents.md) wired in, if `tddy-sandbox-app --specialized-agent` was given. Alternatively a caller may mount the repo into the jail (`MountSpec`, e.g. `tddy-sandbox-app --repo`, read-write) and set the runner's `--cwd` so the agent starts in the real project tree.

**What is copied is a per-backend glob allow-list**, not a fixed set of names: `create(source, globs)` takes the row `tddy_core::backend::context_globs_for_agent` returns for the session's agent, so a Cursor session gets `.cursor/**` and a Claude session does not. Matching goes through `matches_context_globs` (`context_manifest`), which is the single predicate every consumer shares — the copier here, the manifest walk, the daemon's reader and the syncer's delete path. `CONTEXT_EXCLUDE_GLOBS` narrows it further; `.claude/settings.local.json` is withheld because the daemon replaces that file wholesale on a managed session. **Symlinks travel as links** (`context_manifest::links`, `::walk`): an allow-listed link — a glob names its path, or it is the root of a `dir/**` glob — is listed with its root-relative target and recreated by the consumer; the walk never descends it. Its target is pulled in one hop even when no glob names it, but only what `git check-ignore` does not report ignored (`context_manifest::git_ignore`, one batched query per walk stage, failing closed), and never a target that escapes the root or is withheld at any depth by `CONTEXT_EXCLUDE_GLOBS` / `CONTEXT_SECRET_GLOBS`. `is_withheld_through_a_link` withholds a file readable under an excluded name through *any* travelling link. A link at a preamble path is followed instead, listed as a file carrying its target's bytes. `context_reach` is the walk's answer the daemon's reader asks, so the two cannot disagree, and `prepare_context_write` is the guard every writer — this copier included — goes through: each parent component a real directory, its canonical path exactly the logical one. Product contract: [agent-context-sync.md](../../../docs/ft/daemon/agent-context-sync.md).

**The tree is no longer chmod 0444.** Continuous re-sync has to write into the live directory, and a file mode cannot distinguish the host-side syncer (which must write) from the jailed agent (which must not). On darwin the profile emits `(deny file-write* (subpath <context_dir>))`, for the plan's
`SandboxPlan.context_dir`, *after* the project-root allow — seatbelt is last-match-wins, and the context dir sits inside `project_root`, so without that rule the mode was the only thing holding it. The deny is stricter than the mode it replaces: 0444 left directory modes alone, so an agent could still create new files.

`managed_codebase_preamble(replacements)` renders each agent's tool replacements into the preamble: replaced tools get a per-agent delegation clause (`subagent_new_session`/`subagent_prompt`, plus a note that a prompt still running after its grace period answers `{responseId, pending: true}` and is collected with `subagent_await`), except a replaced **`Shell`**, which gets its own paragraph describing the session-action surface (`request_action` authored by the replacing agent, `list_actions`, `invoke_action`) — see [no-bash-mode.md](../../../docs/ft/coder/no-bash-mode.md).

**Manifest and diff** (`context_manifest`): `context_manifest_of_worktree_on(git, fs, root, globs, guidance_files, max_bytes)` lists every allow-listed path with a streamed `sha256` and its size (a link: its target, size 0, the hash of the target's spelling); `diff_manifests(held, served)` decides what a re-sync fetches and deletes, keyed on the hash alone so an unchanged tick transfers nothing. `mark_context_stale`/`clear_context_stale` write and clear a staleness line inside the preamble, so an agent whose sync is failing is told rather than trusting guidance that may have drifted. The manifest and diff values and the diff itself are the rules library's, re-exported.

## Unsupported platforms

macOS (Seatbelt) and Linux (rootless cgroups) are supported. On other platforms — and on Linux/macOS
hosts that can't provide the required isolation (no unprivileged user namespaces, no writable cgroup v2
subtree) — `spawn` returns `SandboxError::Unsupported`. Callers map this to gRPC `failed_precondition`
— no fallback spawn path.

## Consumers

- **`tddy-daemon`**: `start_sandboxed_cli_harness_session` (`tddy-agent-launch`), `sandbox_session.rs`
- **`tddy-tools`**: `sandbox-runner` subcommand (in-jail entrypoint)

The callers that need only the values and pure rules — `tddy-daemon-kernel`, `tddy-sandbox-qemu`,
`tddy-session-split`, `tddy-session-tool-client`, `tddy-session-lifecycle` — depend on the `:api`
(`//packages/tddy-sandbox/api`) alone; the wiring crates and the suites that drive a real jail keep
the implementation.

## See also

- [tddy-sandbox-darwin troubleshooting](../tddy-sandbox-darwin/docs/troubleshooting.md)
- Feature: [claude-cli-session.md](../../../docs/ft/daemon/claude-cli-session.md)
- Feature: [remote-codebase-mode.md](../../../docs/ft/daemon/remote-codebase-mode.md)
