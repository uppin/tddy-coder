# tddy-toolcall architecture

## Overview

The tool-call protocol between an agent's `tddy-tools` process and the host running its session:
the relay listener, its client, and the channels submit results and transitions travel through.

Workspace dependencies: `tddy-workflow`, `tddy-session-store`'s `:api` (the session-action
port the listener answers `ListActions`/`InvokeAction` through), `tddy-rpc`, `tddy-stdio-contract`. It sits below the backends and the
presenter, so it names neither; the presenter drains its queue through
`Presenter::poll_tool_calls`.

`tddy-core` re-exports this crate whole (`pub use tddy_toolcall::*;`), so every `tddy_core::toolcall::…` path consumers name resolves unchanged. New code should name `tddy_toolcall` directly.

## Interface (`api/`, `//packages/tddy-toolcall/api`)

`tddy_toolcall_api::api` holds what a caller names without running the relay: `SubmitResultChannel` and the
relay's client port (`api::client::ToolcallClient`: dispatch a request, ask for an SSH key, read the session's
GitHub token), the CLI's wire shapes (`api::client_wire`), the process-wide submit result (`store_submit_result`, `take_submit_result_for_goal`), the transition port
(`TransitionHandler`, `TransitionRelayOutcome`) with its registration slot, `ToolCallRequest`,
`ToolCallResponse` and `RedactedToken`, and the `ssh-key` values with `SshKeyHandler`. This crate re-exports
it as `tddy_toolcall::api` and at its old `toolcall::…` paths. The presenter, the workflow engine and the
agent backends depend on the `:api`. The two slots are rendezvous points between the listener and the
workflow; they hold no decision and no I/O. The listener, the socket client (`SocketToolcallClient`), the other executors' slots and every
dispatch function are in the implementation.

## Toolcall (`toolcall`)

- **store_submit_result / take_submit_result_for_goal**: Shared storage for submit results. Presenter writes via tool executor; workflow reads. Key: goal name; Value: JSON string.
- **ToolCallRequest / ToolCallResponse**: IPC types. **SubmitActivity** (goal, data) notifies the presenter for activity-log lines only—the relay has already acknowledged `submit` on the wire. **Ask** (questions, response_tx) and **Approve** (tool_name, input, response_tx) block until `Presenter::poll_tool_calls` completes the oneshot. Responses: SubmitOk, SubmitError, AskAnswer, ApproveResult, Error.
- **start_toolcall_listener**: Unix domain socket listener. Each accepted connection is served by a **`ToolcallRpcService`** (`toolcall/listener.rs`) hosted over `tddy-rpc` and the `StdioFraming` port (the framing the binary installed, opened as `RequestTransport::UnixSocket`, so every request the listener hosts is stamped as arriving over a Unix socket) — not a raw JSON line — dispatching by RPC method name (`Submit`/`Ask`/`Approve`/`ListActions`/`InvokeAction`/`Build`/`BuildList`). The wire *payloads* are the same JSON shapes the original newline-delimited protocol used (the `*Wire` structs, `ToolCallResponse::to_json_line()`); only the framing changed. For **`Submit`**: persists via `store_submit_result`, returns **`SubmitOk` immediately**, then `try_send`s `SubmitActivity` to the presenter queue (full queue or disconnect skips activity notification but does not affect the client). For **`Ask`** / **`Approve`**: forwards to the presenter with a oneshot and waits for the response before returning it. `ListActions`/`InvokeAction` are handled directly in the listener (no presenter involved), through the `SessionActionEngine` the program registered with **`register_session_action_engine`** (first registration wins; `tddy-coder` and `tddy-daemon` register one). With none registered both verbs are refused, naming that call (`invoke-action` with exit code 1); `Build`/`BuildList` dispatch to the registered `BuildExecutor`.
- **`toolcall::client::dispatch_toolcall`**: the client-side counterpart, in this crate beside the listener it speaks to — connects to `TDDY_SOCKET`, opens the stream with the installed framing (`RequestTransport::UnixSocket`), and calls the RPC method matching the wire request's `"type"` field. `SocketToolcallClient` (`toolcall/socket_client.rs`, built over an `Fs`) implements the `ToolcallClient` port with it; `tddy-tools-cli` installs that into `tddy-tools`, which names the port only. Both ends of one wire are defined together, so a change to the framing cannot be made to one and not the other.
- **`toolcall::install_stdio_framing`**: the binary hands the process its framing once, at startup ([the port](../../tddy-stdio/docs/stdio-endpoint.md#the-stdioframing-port)). Without it, starting a listener or dispatching a request fails with `NoStdioFraming`.
- **`api::client_wire`** (also `toolcall::client_wire`): the CLI's request/response shapes, beside their `*RequestWire` counterparts. `AskQuestionItem` re-exports **`tddy_workflow::QuestionOption`** rather than declaring a second copy of it.
- **TDDY_SOCKET**: the listener's path as `tddy-tools` holds it. A headless coding agent's environment carries no `TDDY_*` variable: the `tddy-tools` it runs finds the path in `--socket` or the `.tddy/session.json` pointer the turn wrote, then `TDDY_SOCKET` itself, and adopts it as `TDDY_SOCKET` at start-up ([tddy-tools session resolution](../../tddy-tools/docs/session-resolution.md)).

## The `github-token` verb

A tool asks for the session's GitHub token at the moment it needs one; the token is never delivered in
an environment variable or a file.

- **Wire.** `github-token` is a JSON verb on the existing toolcall service (RPC method
  `GithubToken`, `GITHUB_TOKEN_METHOD`), not a `.proto` message: nothing to regenerate. The request
  names no session, project or account. The listener's socket is bound per session and carries its
  handlers per instance, as `spawn-conversation` does, so the socket **is** the
  identity: a tool can only ask about its own session.
- **Handler.** `GithubCredentialHandler`, registered on the listener per instance. A listener with no
  handler answers with a *no credential handler* error; there is no fallback.
- **Answer.** `ToolCallResponse::GithubTokenOk` holds a `RedactedToken`, whose `Debug` is fixed text,
  and the listener's `[send]` log line withholds it. A refusal travels as
  `{"status":"error","message":…}` carrying the host's words verbatim.
- **Client.** `request_github_token(socket)` and `request_github_token_from_session()` (which reads
  `TDDY_SOCKET` only to learn whom to ask) live here, beside the listener they speak to, because both
  `tddy-tools` and the workflow actions use them and `tddy-tools` depends on `tddy-workflow-recipes`.
  A missing `TDDY_SOCKET` is an error naming it.
- **Who answers.** Where the session's agent talks to the daemon's own listener, the daemon's
  `SessionGithubCredential` answers
  ([session identity](../../tddy-session-lifecycle/docs/session-identity.md)). A `tddy-coder` tool
  session's listener binds a handler that relays to the daemon over the per-OS-user host-session socket
  ([coder wiring](../../tddy-coder/docs/host-session-wiring.md)).

Pinned by `tests/github_token_request_acceptance.rs`.

### The `ssh-key` answer's `agent_socket`

`SshKeyResponse::Ready { agent_socket: Option<String> }` (`ssh_key.rs`; `SshKeyResponse::ready()` and
`ready_with_agent(socket)`) carries the daemon-host agent socket the host verified or loaded the key
into. It is serialized only when set (`skip_serializing_if`, `default` on read), so an older peer's
bare `ready` still parses. It is a path, never a secret.

### The `GITHUB_SOURCE_ENV` variable and Local gh

For a project set to Local gh the token is not asked of the session host at all. The session is told
where its token comes from by one non-secret variable, `TDDY_GITHUB_SOURCE` (`GITHUB_SOURCE_ENV`),
whose value `local_gh_source_value(host)` / `parse_github_source` write and read as `local-gh:<host>`.

- **`SessionTokenSource::from_environment()`** gives `LocalGh { hostname, gh_program }` when the
  variable is set, and `HostSocket(TDDY_SOCKET)` otherwise. A malformed value is an error and never a
  reason to ask the host instead.
- **`request_github_token_from(&source)`** runs `gh auth token --hostname H` in the calling process,
  with `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN` and `GITHUB_ENTERPRISE_TOKEN` withheld, and
  never touches the socket. A logged-out or missing `gh` is reported in `gh`'s own words. For a
  host-socket source it is the call above.
- **`request_github_token_from_session()`** goes through the source, so `tddy-tools`, the workflow
  actions and `tddy-coder`'s tool availability (`github_pr_tools_available`) read `gh` when the session
  is Local gh, as the session's OS user, each time a step needs a token. No token crosses a session
  socket.

Pinned by `tests/github_token_from_local_gh.rs` and `tests/github_source_from_environment.rs` (a
process-environment lock serializes them) and the unit tests in `github_token_client.rs`. They carry
their own small `gh` stubs rather than `tddy_testing_commons::a_gh_cli`, because that crate depends on
`tddy-core`, which depends on this one; change the three stubs together.
