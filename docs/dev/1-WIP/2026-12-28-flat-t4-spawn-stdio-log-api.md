# Flat dependencies, tranche 4: stdio framing through its contract (#flat-t4 12)

**Type**: Refactor
**Complexity**: 2/5

## Responsibility
1. **`tddy-sandbox-runner` and `tddy-supervisor` open their channels through the `StdioFraming` port**
   (`tddy-stdio-contract`, `contract/src/lib.rs:55-67`) instead of building `tddy_stdio::StdioEndpoint`. Each gets
   an install slot, copied from `tddy-daemon-sandbox/src/stdio_framing.rs:1-20`; the programs install
   `tddy_stdio::framing()` (`tddy-stdio/src/framing.rs:14`), tests install `tddy_stdio_testing::framing()`. The
   framed pump stays in `tddy-stdio`; the callers keep only which channel to open and what to host on it.
2. **`tddy-index-daemon`** drops an unused dependency: only its `whole` binary (`whole/src/serve.rs:190`) names
   `tddy_stdio`, and the binary keeps its own dependency.

## Rows cut
P478 index-daemon>stdio; P508 sandbox-runner>stdio; P553 supervisor>stdio.
**Restored:** P65, P193, P359, P345, P590 (see Decisions).

## Boundaries
- Classes: deep `tddy-sandbox-runner`, `tddy-supervisor`, `tddy-index-daemon`, `tddy-spawn` (dev-dep only);
  contract `tddy-stdio-contract`; library for tests `tddy-stdio-testing`; wiring `tddy-sandbox-runner-whole`,
  `tddy-supervisor-whole`, `tddy-daemon`; tests only `tddy-integration-tests`,
  `tddy-sandbox-darwin/whole/wiring-tests`, (after #1544) `tddy-daemon-sandbox/whole/wiring-tests`.
  New edges: `tddy-supervisor` → `tddy-stdio-contract`; `tddy-supervisor`, `tddy-spawn` (tests) →
  `tddy-stdio-testing`; `tddy-sandbox-runner-whole`, `tddy-supervisor-whole` → `tddy-stdio`; `tddy-daemon` →
  `tddy-supervisor`. **Adds no edge from a deep module to the implementation of another, and no allowlist row.**
  Adds no `tddy_core::` path and no re-export through `tddy-core`.
- No new package, part or api; no class change.
- Sizes (`lines.py`, prod/tests): supervisor 6222/6685, sandbox-runner 2921/1985, index-daemon 3835/6399; each
  moves by under 40 lines. Treatment: none.
- Out of scope: every restored row; P531 session-lifecycle>stdio (HL2); P311 (HL2).

## Dependencies
None. Overlaps, lines at their heads: **SB2 #1544** (`0c67781c0`) rewrites `tddy-sandbox-runner`'s `lib.rs`,
`runner.rs`, `BUILD.bazel`, `Cargo.toml`, moves `tool_egress_allowlist_acceptance.rs` to
`tddy-daemon-sandbox/whole/wiring-tests/tests/` (its `run_sandbox_runner` call is then line 255), and adds a line
after `tddy-daemon/src/runtime/build_context.rs:147`. **PR2 #1548** (`e8a70208d`) swaps `tddy-pty` for
`tddy-pty-terminal` in sandbox-runner `BUILD.bazel:9`, `Cargo.toml`, `runner.rs:64`. Both are queued ahead: this PR
lands **second**, and rebases onto them (keep both sides; every line here is beside theirs, not in it).

## Plan
Lines are master `d1220694c`. Rust edits with the Edit tool only.

1. **Slots.** Copy `packages/tddy-daemon-sandbox/src/stdio_framing.rs:1-20` to
   `packages/tddy-sandbox-runner/src/stdio_framing.rs` and `packages/tddy-supervisor/src/stdio_framing.rs` (first doc
   line: "...what the runner hosts its tool IPC and `--stdio` service over." / "...what the privileged socket's
   server and clients speak."). Each `lib.rs` adds, as daemon-sandbox `src/lib.rs:52-55` does:
   `mod stdio_framing;` and `pub use stdio_framing::{install_stdio_framing, stdio_framing, NoStdioFraming,
   StdioFramingAlreadyInstalled};` (sandbox-runner after `pub mod runner;` at `src/lib.rs:15`; supervisor after
   `pub mod socket;`, `src/lib.rs:50`, as a private `mod`).
2. **P508, `tddy-sandbox-runner/src/runner.rs`.**
   - `start_tool_ipc_server` (`:1264`): first line `let framing = crate::stdio_framing()?;`; inside the accept loop
     clone it into the task (`let framing = Arc::clone(&framing);`) and replace `:1285-1291` with
     `let connection = framing.open(Box::new(read_half), Box::new(write_half), Arc::new(service),
     tddy_rpc::RequestTransport::UnixSocket); connection.run.await;`.
   - `serve_over_stdio` (`:1698`): replace `:1711-1714` with `let framing = crate::stdio_framing()?;` and
     `let connection = framing.open(Box::new(tokio::io::stdin()), Box::new(tokio::io::stdout()),
     Arc::new(tddy_service_interface::proto::sandbox::SandboxServiceServer::new(service)),
     tddy_rpc::RequestTransport::Pipe); connection.run.await;` (`Pipe` is what `from_process_stdio` stamps,
     `tddy-stdio/src/endpoint.rs:82-89`). `open` is `StdioFraming::open(&self, Reader, Writer, Arc<dyn RpcService>,
     RequestTransport) -> StdioConnection` (`contract/src/lib.rs:57-66`).
   - `BUILD.bazel:12` and `Cargo.toml:20`: delete `tddy-stdio` (the contract at `:13`/`:21` stays).
   - Install: `whole/src/main.rs`, first line of `main` (`:39`):
     `tddy_sandbox_runner::install_stdio_framing(tddy_stdio::framing()).expect("the stdio framing is installed
     once, at startup");` (as `tddy-coder-cli/src/main.rs:47-48`); `whole/BUILD.bazel` deps add
     `"//packages/tddy-stdio"`, `whole/Cargo.toml` adds `tddy-stdio = { path = "../../tddy-stdio" }`.
   - In-process runs install before they call: `tddy-integration-tests/tests/sandbox_egress_relay_tls.rs:207`
     (`let _ = tddy_sandbox_runner::install_stdio_framing(tddy_stdio::framing());` — it already depends on
     `tddy-stdio`, `BUILD.bazel:12`); `tddy-daemon-sandbox/tests/tool_egress_allowlist_acceptance.rs:246` (after
     #1544: `.../whole/wiring-tests/tests/...:255`) and `tddy-sandbox-darwin/whole/wiring-tests/tests/
     sandbox_runner_acceptance.rs:166,210,283` with `tddy_stdio_testing::framing()` (both already have the dev-dep).
3. **P553, `tddy-supervisor`.**
   - `src/client.rs:13`: `use tddy_stdio::{StdioEndpoint, StdioRpcClient};` → `use tddy_stdio_contract::StdioClient;`.
     Field `:40` and `forward_frames` param `:386` become `Arc<dyn StdioClient>`. In `connect` (`:75-98`), **after**
     the `UnixStream::connect` (so a missing socket still fails `Unavailable` with its path, as
     `tddy-spawn/tests/os_user_shell.rs:76-110` expects), `let framing = crate::stdio_framing().map_err(|error|
     SupervisorError::Unavailable { message: format!("{}: {error}", socket_path.display()) })?;` then
     `let connection = framing.open(Box::new(reader), Box::new(writer), Arc::new(NoInboundService),
     tddy_rpc::RequestTransport::UnixSocket);` with `transport: connection.client` and
     `connection: Arc::new(Connection(tokio::spawn(connection.run)))`. `call_unary`/`call_server_stream`
     (`:289`, `:367`) are `RpcClientTransport`, the supertrait of `StdioClient` (`contract/src/lib.rs:40-42`).
   - `src/server/listener.rs`: `serve` (`:107`) takes a third parameter `framing: tddy_stdio_contract::Framing`;
     `:11` goes; `:188-199` become `let connection = framing.open(Box::new(reader), Box::new(writer),
     Arc::new(service), tddy_rpc::RequestTransport::UnixSocket); tokio::spawn(async move { connection.run.await;
     drop(slot); });`. Its one caller, `src/lib.rs:130`, passes it; `run_on` takes it first, after the config load
     at `src/lib.rs:93`: `let framing = crate::stdio_framing()?;` (a supervisor with no framing fails to start).
   - `BUILD.bazel:8`, `Cargo.toml:31`: `tddy-stdio` → `tddy-stdio-contract` (`//packages/tddy-stdio/contract:
     tddy-stdio-contract`, `path = "../tddy-stdio/contract"`); dev-deps add `//packages/tddy-stdio-testing` /
     `tddy-stdio-testing = { path = "../tddy-stdio-testing" }`.
   - Tests: `tests/supervisor_call_deadline.rs:19` goes; the fake peer `:70-76` becomes
     `let connection = tddy_stdio_testing::framing().open(Box::new(reader), Box::new(writer),
     std::sync::Arc::new(StartsThenGoesQuiet), tddy_rpc::RequestTransport::UnixSocket); tokio::spawn(connection.run);`;
     `a_client_of` (`:108`) first runs `let _ = tddy_supervisor::install_stdio_framing(tddy_stdio_testing::framing());`.
     The same line goes first in `tests/support/mod.rs` `client()` (`:408`) and before the connect loop at `:612`.
   - Install: `whole/src/main.rs:93` (after `install_logger();`) the same `.expect` line as step 2 with
     `tddy_supervisor::install_stdio_framing`; `whole/BUILD.bazel` + `whole/Cargo.toml` add `tddy-stdio`.
     Daemon: after `tddy-daemon/src/runtime/build_context.rs:147` add
     `let _ = tddy_supervisor::install_stdio_framing(tddy_stdio::framing());` (one install point for `tddy-daemon`
     `main.rs:122` and `tddy-desktop` `daemon_host.rs:73`, both via `runtime::build`); `tddy-daemon/BUILD.bazel` deps
     add `"//packages/tddy-supervisor"`, `Cargo.toml` adds `tddy-supervisor = { path = "../tddy-supervisor" }` and
     rewords the comment at `:86-88` (it now installs the supervisor's framing too).
   - `tddy-spawn/tests/os_user_shell_through_a_supervisor.rs`: before `run_on` (`:93`) add the
     `tddy_stdio_testing` install line; `tddy-spawn` dev-deps add `tddy-stdio-testing` (BUILD + Cargo).
4. **P478**: delete `"//packages/tddy-stdio"` (`tddy-index-daemon/BUILD.bazel:14`) and `tddy-stdio = ...`
   (`Cargo.toml:43`).
5. **Cargo.lock** (dependency lists only): `tddy-index-daemon` (`:13798`) −tddy-stdio; `tddy-sandbox-runner`
   (`:14701`) −tddy-stdio; `tddy-sandbox-runner-whole` (`:14738`) +tddy-stdio; `tddy-supervisor` (`:15567`)
   −tddy-stdio +tddy-stdio-contract +tddy-stdio-testing; `tddy-supervisor-whole` (`:15595`) +tddy-stdio;
   `tddy-spawn` (`:15455`) +tddy-stdio-testing; `tddy-daemon` (`:12899`) +tddy-supervisor. Keep each list sorted.
6. Delete the three row files and their `LOCKED_ROWS` lines (contract commit).

## Verification
- `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all` green.
- `-Dwarnings` build of every target of `tddy-sandbox-runner`, `tddy-supervisor`, `tddy-index-daemon` (+ `whole`
  parts), `tddy-spawn` tests, `tddy-daemon` (expunge first, ~10 targets per command), `tddy-integration-tests`'s
  `sandbox_egress_relay_tls`, the daemon-sandbox wiring test.
- Run: `//packages/tddy-supervisor:test-supervisor_call_deadline`, the sandbox-runner tests, `sandbox_egress_relay_tls`.
- `bash scripts/run-ci-script-checks.sh`; `rustfmt --edition 2021 --check` on the changed `.rs` files.

## Decisions
Pass 2 (orchestrator's model), 2026-12-29:

1. **Slot, not a parameter.** Both crates reach their channels from free functions and from `SupervisorClient::connect`,
   called by `tddy-spawn` in seven places; a `Framing` parameter would ripple into every one of them. The install
   slot is the shape `tddy-daemon-sandbox` and `tddy-session-tool-client` already have. A missing install fails
   loudly: `run_on` and `start_tool_ipc_server` refuse to start, `connect` returns `Unavailable` naming the socket.
   `connect` looks the framing up only after the socket answered, so every test that points at a missing socket is
   unchanged. Alternative rejected: reclassifying the duplex pump as a library part (a class change to clear a row).
2. **`LOCKED_ROWS` lines go with the row files**, as #1540 and #1544 did, though the comment above it says never.
3. **P65, P193, P359 restored (spawn callers): each is its own cascade.** The callers do not just name values: they
   spawn. host-service and cli-sessions fall back to an in-process `run_capture_as_user` / `start_output_as_user` /
   `run_output_as_user` (`tddy-spawn/src/spawn_as_user.rs:122,163,198`) whenever no supervised runner is set, from
   constructors with no port to take one (`GithubCli::at`/`on_spawn_child_path`, used by agent-launch, daemon-rpc,
   session-lifecycle and telegram; tmux's free functions, used by agent-launch). Telegram duplicates the web start
   path (`build_spawn_request` + `spawn_as_user` | `spawn_session_via_supervisor`, `workflow_spawn.rs:249-358`) and
   ten tests name `SpawnBackendChoice`. Follow-ups: **SPN1 as-user process port** (`tddy-spawn/api`: `UserRunOutput`,
   `BrokeredUserRunner` + `is_supervised`/`run_blocking`, an `AsUserProcesses` port, `SpawnBackendChoice`; the path
   helpers re-point to `tddy-daemon-kernel-privilege`, which already owns them: P193, P65's tmux part);
   **SPN2 session-spawn port** (P359, then P148/P308); P65's supervised PTY (`supervisor_pty.rs:37,98,134`) with SC1.
4. **P345 restored (spawn>supervisor).** `tddy-spawn` holds a live `SupervisorClient` in seven places and decodes
   its generated proto stream types (`supervisor_spawn.rs:30-33`) and passes fds (`pty_broker::recv_fd_over_socket`);
   cutting it needs a `tddy-supervisor/api` with the request types and a client port, and two spawn tests that run
   the real server (`run_on`, `policy::resolve_spawn_env`) moving to a wiring-tests part. Follow-up **SC1
   supervisor-client port** (P345, P311, P65's PTY part).
5. **P590 restored (presenter>log).** The presenter drives the process-global logger (`redirect_debug_output`,
   `resolve_log_defaults`, `workflow_runner.rs:435,535,654`). A port needs injecting where the presenter is built,
   and its production builder is `tddy-coder` (`run.rs:1659,3201,3214`), itself a deep module, so the sink has to be
   threaded from `tddy-coder-cli` through `run_main`; `run_workflow` (17 parameters) needs a parameter struct. That is
   HC1's re-plumbing of `run_main`, or C5's logging node; fold P590 into C5 (it can create `tddy-log/api`).
