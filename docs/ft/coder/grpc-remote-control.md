# gRPC Remote Control

**Status:** Stable

## Summary

`tddy-coder` and `tddy-demo` support a `--grpc` flag that starts a gRPC server alongside the TUI. The gRPC server exposes a bidirectional streaming RPC that connects to the same Presenter instance as the TUI, enabling programmatic remote control of the application — sending `UserIntent`s and receiving `PresenterView` events — analogous to Selenium/Playwright for browser automation.

They also support a `--stdio` flag serving the same remote-control surface (`tddy.v1.TddyRemote/Stream`) over the process's own stdin/stdout via `tddy-stdio`, instead of a TCP port. `--stdio` runs *concurrently* with `--grpc` when both are passed (they're independent transports onto the same Presenter) but is exclusive with local TUI/plain-mode dispatch, since fd 1 can't be shared between RPC framing and terminal rendering — no local view is rendered under `--stdio`. See [Stdio transport](#stdio-transport) below.

A client is sent the current state when it connects, so one that connects after a question was asked is told the question.

## Background

The TUI is the only way to interact with the running application. There is no programmatic interface for:

- Automated E2E testing of the full app (keyboard simulation + screen assertions)
- External tooling that wants to drive the workflow programmatically
- Integration with other systems that need to observe or control the TDD workflow

The Presenter follows MVP architecture: it accepts abstract `UserIntent`s (not raw key events) and fires `PresenterView` callbacks. This abstraction boundary is the natural point to attach a remote control interface.

## Transport stack (reference)

Remote control and terminal streaming use these workspace crates:

- **`tddy-rpc`**: Transport-agnostic RPC types, streaming, `RpcService` trait, optional tonic adapters.
- **`tddy-codegen`**: Generates service traits and server glue from protos.
- **`tddy-service`**: Service implementations (`TddyRemoteService`, `DaemonService`, `TerminalService`, token and auth handlers). Tonic-generated code lives here; protos under `packages/tddy-service/proto/`.
- **`tddy-livekit`**: LiveKit participant adapter: maps `RpcRequest` ↔ `RpcMessage` over data channels; depends on `tddy-rpc` for the envelope protocol.
- **`tddy-connectrpc`**: Connect-RPC HTTP handlers for browser clients (e.g. `TokenService`, `AuthService`) where applicable.

Application code wires `tddy-service` + `tddy-livekit` (and Connect-RPC) at runtime.

## Stdio transport

`--stdio` serves the same `TddyRemote` surface over `tddy-rpc`/`tddy-stdio` (see [rpc-multi-transport.md](rpc-multi-transport.md)) instead of a `tonic::transport::Server`:

- **Stdio-safe core** (`tddy_core::stdio_safety`): before serving, force-overrides any `LogOutput::Stdout` logger destination to stderr and redirects real stderr to a log file (`redirect_fd_to_file`, generalizing `--daemon`'s stderr-redirect pattern) — stdin/stdout stay live for RPC framing, unlike `--daemon`'s fully-null stdio. `--stdio` is dispatched before any TUI/plain-mode fallback, so `plain.rs`'s direct stdin/stdout usage can never run concurrently with the RPC framing.
- **Dual-codegen'd `TddyRemote`**: `tddy-service/build.rs` generates `TddyRemote` twice — once via `tonic_build` (the original, canonical pass) and once as an `RpcService` (`crate::proto::remote`, via `tddy-codegen`'s `TddyServiceGenerator`), `extern_path`-reusing the same message types from the tonic pass so both trait impls on `TddyRemoteService` speak identical wire types (mirrors `terminal.proto`'s dual-codegen pattern). The two trait impls duplicate the same business logic against different wrapper types (`tddy_rpc::{Request,Response,Streaming,Status}` vs. `tonic::{Request,Response,Status}`) rather than delegating — the established pattern for every dual-transport service in this codebase.
- **`tddy-sandbox-runner`** also supports `--stdio` for its own `SandboxService` (PTY/session-control for sandboxed sessions) — see [tddy-sandbox architecture](../../../packages/tddy-sandbox/docs/architecture.md#control-channel-transport) for that transport's design and current status (proven through a real Seatbelt jail; not yet wired into `tddy-daemon`'s actual session-lifecycle call sites — tracked in `docs/dev/TODO.md`).

## Requirements

### 1. Service layer: `tddy-service`

The workspace member that defines:

- Proto service definitions (`.proto` files) including bidirectional streaming `TddyRemote`
- Tonic-generated server and client code
- `TddyRemoteService` / `DaemonService` implementations that bridge gRPC streams to the Presenter's event bus
- The programs construct `TddyRemoteService` from a view factory (`Presenter::connect_view`), not from the Presenter itself

### 2. Proto service definition

```protobuf
service TddyRemote {
  rpc Connect(stream ClientMessage) returns (stream ServerMessage);
}
```

- **ClientMessage**: Carries `UserIntent` variants (SubmitFeatureInput, AnswerSelect, QueuePrompt, Quit, etc.)
- **ServerMessage**: Carries `PresenterView` callback events (mode_changed, activity_logged, goal_started, state_changed, workflow_complete, agent_output, inbox_changed)

Both directions carry the full set of events for bidirectional mirroring.

### 3. Event bus in Presenter

Replace the single `V: PresenterView` generic with a broadcast channel pattern:

- Presenter emits `PresenterEvent` variants to a broadcast channel
- TUI subscribes and maps events to its view updates
- gRPC subscribers receive the same events and stream them to connected clients
- UserIntents arrive from any subscriber (TUI keyboard, gRPC client) via an mpsc channel back to the Presenter

### 4. CLI integration

- `--grpc` flag added to both `CoderArgs` and `DemoArgs` (via shared `Args`)
- When `--grpc` is passed: start gRPC server on a configurable port (default: `50051`), then run TUI as normal
- Both TUI and gRPC operate on the same Presenter instance simultaneously
- Optional `--grpc-port <port>` to override the default
- `--stdio` flag, also on both `CoderArgs`/`DemoArgs`: serves `TddyRemote` over stdin/stdout (see [Stdio transport](#stdio-transport)). Runs concurrently with `--grpc` if both are passed; skips local TUI/plain-mode rendering entirely (no `CapturingWriter::headless()` — simpler, matches `--daemon`'s existing "headless, no local view" precedent).

### 5. Daemon mode

The `--daemon` flag starts a headless gRPC server (no TUI) suitable for systemd deployment. The process runs indefinitely and serves multiple sessions sequentially.

**Session lifecycle via gRPC**:
- **Stream RPC**: Clients send `StartSession` with a prompt; daemon creates a session, runs the plan step, streams events (SessionCreated, ModeChanged with PlanReview for plan approval, WorkflowComplete). Client responds with `ApprovePlan`; the daemon automatically creates a worktree from `origin/master` and continues the workflow.
- **GetSession**: Returns session status (Active, Completed, Failed) by reading changeset.yaml from disk.
- **ListSessions**: Lists all sessions with their status.

**Session states**: Pending, Active, WaitingForInput, Completed, Failed.

**Git worktree management**:
- Each session gets a git worktree via `git worktree add` from `origin/master` (after `git fetch`). Worktrees live in `.worktrees/` relative to the repo root.
- The worktree path is persisted in `changeset.yaml` (`worktree`, `branch`, `repo_path`). The agent's working directory is set to the worktree path for post-plan steps.
- Branch and worktree names come from the plan agent's `branch_suggestion` and `worktree_suggestion`; worktree creation is automatic after plan approval (no separate elicitation).

**Agent commit & push**: The final workflow step's system prompt instructs the agent to commit all changes and push to the remote branch. The branch name is established during session creation and stored in the changeset.

**Changeset extensions**: `worktree`, `branch`, `remote_pushed` fields.

**Configuration**: Sessions base is `~/.tddy/sessions`. Port defaults to 50051 (`--grpc`). Graceful shutdown on SIGTERM. Optional `--web-port` and `--web-bundle-path` serve tddy-web static assets over HTTP alongside gRPC. When using LiveKit, `--livekit-api-key` and `--livekit-api-secret` (or env vars) generate tokens locally and auto-refresh by reconnecting before expiry; `--livekit-token` is an alternative for pre-generated tokens.

**Session metadata (daemon spawn)**: When spawned by `tddy-daemon`, `tddy-coder` writes `.session.yaml` with `project_id` (and accepts `--project-id`). Worktrees under the repo still follow `tddy-core` worktree flow from the **main repo** path; see [daemon project concept](../../daemon/project-concept.md).

### 6. Terminal streaming (TUI mode and daemon)

**StreamTerminal** (TUI mode with `--grpc`): Server-streaming RPC delivers raw ANSI bytes from ratatui/crossterm. Multiple clients share one broadcast; slow clients may miss frames.

**StreamTerminalIO** (daemon with LiveKit or gRPC): Per-connection virtual TUI. Each RPC connection gets its own headless ratatui instance (`VirtualTui`) via `ViewConnection`. Presenter exposes `connect_view()` → state snapshot + event_rx + intent_tx. Client keyboard input is parsed by the virtual TUI into `UserIntent`s. When the client disconnects, the virtual TUI is stopped. `TerminalServiceImplPerConnection` and `TddyRemoteService::with_view_connection_factory` create one VirtualTui per `StreamTerminalIO` call. Daemon with LiveKit exposes TerminalService (per-connection VirtualTui) instead of EchoService. Each connection's output is stamped with contiguous `start_offset` / `end_offset`; the first frame, and every full repaint (a resize, or a `request_snapshot` on any later input message), is sent led by RIS with `snapshot = true` — a requested repaint never resizes. See [Terminal sessions § Room-carried terminals](../daemon/terminal-sessions.md#room-carried-terminals-terminalterminalservicestreamterminalio).

**Terminal resize**: Local event loop handles `Event::Resize` with `terminal.clear()` for a clean redraw. Virtual TUI accepts `\x1b]resize;cols;rows\x07`; after `terminal.resize()` it calls `terminal.clear()` and resets the frame buffer so the next render sends a full frame to the client. Scroll offsets are clamped after resize.

**Status bar**: The status line includes a leading activity indicator and optional workflow session segment before `Goal:`. In agent-active workflow modes the indicator is a fast cycling spinner and goal elapsed advances each frame; in clarification waits (select, multi-select, text input) the displayed goal elapsed stays fixed and the indicator pulses on a one-second cadence (·/•). `VirtualTui` uses the same `draw()` path as the local TUI; autonomous re-render intervals follow those semantics. See [TUI status bar](tui-status-bar.md).

### 7. Codegen tooling

- Use **Buf** for proto management and code generation (prost plugin) where configured
- Add `buf` to the Nix flake devShell
- Proto files live in `packages/tddy-service/proto/` (and LiveKit envelope protos under `packages/tddy-livekit/proto/` as needed)

## Success Criteria

1. `tddy-demo --grpc` starts both TUI and gRPC server
2. A gRPC client can connect and send a `SubmitFeatureInput` intent
3. The gRPC client receives `PresenterView` events (mode changes, activity log entries, etc.) as the workflow progresses. When a workflow completes with an empty inbox, clients receive `ModeChanged(FeatureInput)` and can immediately send a new `SubmitFeatureInput` to start another workflow
4. The TUI and gRPC client see the same state — sending an intent from either side updates both
5. Integration tests in `tddy-service` and end-to-end tests in `packages/tddy-e2e/coder` verify bidirectional event flow against a running gRPC server and presenter
6. `./test -p tddy-service` and the `packages/tddy-e2e/coder` suites cover the remote-control surface

### E2E Testing

`packages/tddy-e2e/coder` holds the end-to-end tests that use this gRPC interface:

- **gRPC-driven tests**: Connect as a client, send intents, assert on presenter events (e.g. `grpc_clarification`, `grpc_full_workflow` in `packages/tddy-e2e/coder/tests/`, which start `tddy-coder` through the `tddy-e2e-coder` rig)
- **Terminal tests**: Read the terminal the program streams to a remote client and press its keys (`grpc_terminal_rpc`, `grpc_terminal_clients`, `grpc_terminal_snapshot`, in the same directory)
- **Tests of the program's own terminal**: Start the program in a pseudo-terminal, assert on what it draws there (`own_terminal`)
- The program runs with the stub agent (`--agent stub`) for deterministic, fast tests

## Affected Features

- [planning-step.md](planning-step.md) — Presenter architecture changes (event bus)
- [implementation-step.md](implementation-step.md) — Presenter architecture changes (event bus)
