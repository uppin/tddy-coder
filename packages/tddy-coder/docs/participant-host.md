# Participant host

`tddy-coder` serves its RPC surface as a room participant through a port, so the library names no
LiveKit crate. The binary crate `tddy-coder-cli` (binary name `tddy-coder`) supplies the transport.

## The port

`tddy_coder::participant_host`:

- `SessionParticipantHost::serve(ParticipantJoin, MultiRpcService, ParticipantOptions) ->
  ServedParticipant` hosts the surface in a room.
- `ParticipantJoin` is the URL, the identity and a `ParticipantAuth`: `Credentials { api_key,
  api_secret, room, ttl }` (the host mints for `room`, and re-mints on reconnect) or `Token(String)`
  (the room is the one the token was minted for).
- `ParticipantOptions` carries the metadata `watch::Receiver`, the codex-OAuth watch path, the
  projects-registry directory, `reconnect`, and the shutdown flag.
- `ServedParticipant` is the participant's task. It ends when the room does or on shutdown; dropping
  it does not stop the participant. `ended()` resolves when it has ended.
- `SessionParticipantHost::open_token_service(api_key, api_secret, ttl)` returns the
  `token.TokenService` entry the coder serves next to its surface, minting room tokens for other
  participants. It asks for no session token, so each caller says why its registration may be open;
  the reserved `daemon-` prefix and the identities peer discovery could take for a daemon are still
  refused. The default refuses to build it.
- `NoParticipantHost` refuses every call, naming the identity and URL (or the missing minting).
  `tddy-demo` wires it, so a LiveKit flag on the demo is refused when it asks to join.

## Join policy

`participant_join_from_cli(url, room, identity, token, credentials)` is the policy both of `run.rs`'s
modes ask for: with API credentials the coder re-mints for its room and reconnects
(`PARTICIPANT_TOKEN_TTL`, six hours); with only a token it serves once, with that token.
`serve_until_ended` serves and waits, logging a refusal rather than returning it, so the workflow
keeps running without the room.

`run_main(git, fs, args, host, engines, specialized)` and
`run_with_args(git, fs, args, shutdown, host, engines, specialized)` take a `RunGit` and the host.
`RunGit` is the resolved git program, its plumbing, the workflow recipes (`WorkflowRecipes`) and what reads the goal
reports (`GoalReports`); `tddy_coder_cli::wire_git` builds it.
`RunEngines` holds what else the run is handed: the task-registry factory, the action runtime, the tool
host, the exec-tool engine, the PTY spawner, the session catalogs and the `SessionBuildServer` (the BSP
entry a session's participant mounts), the `RpcSurfaces` and the `LocalTui` (the UI a run draws in the
terminal it was started in). `tddy_coder_cli::wire_engines` builds them
for `tddy-coder` and `tddy-demo`. Every join site in
`run.rs` (daemon and TUI, with and without credentials) goes through it. The daemon-spawned session
participant (`session_participant::spawn_session_participant_with`) joins once, under its session
identity, with its token.

## The RPC surfaces

`tddy_coder::rpc_surfaces::RpcSurfaces` builds what a run serves, one method per transport. The coder
says which presenter, session entries and sign-in; `tddy_coder_cli::ServiceSurfaces` builds the
services, so `tddy-coder` names no implementation of `tddy-service` or `tddy-github`.
`SessionParticipantOptions::surfaces` hands the same port to a spawned session participant.

| Method | Serves, in this order |
|---|---|
| `grpc` | `TddyRemote`; with a daemon run's presenter channels, `PresenterObserver` and `PresenterIntent`; the terminal |
| `stdio` | `TddyRemote` |
| `web` | `test.EchoService`; the token service, if any; `auth.AuthService`, if any; reflection |
| `room` | `terminal.TerminalService`; the token service, if any; the loopback tunnel; the session entries; `TddyRemote`, `AcpService`, reflection |
| `session` | the entries; reflection |
| `terminals` | `terminal_session.TerminalSessionService` over the coder's `SessionTerminals` |

The coder answers who is calling, which terminals run, who drives them and what it refuses; the binary maps the
service's terminal kinds to `AskedTerminal` (`session_terminals`). The coder refuses `WatchTerminalControl` itself.

The web sign-in is a `WebSignIn` value (stub or confidential client). Its `auth.AuthService` has no
session-token signer: it completes no login. A daemon run's room serves no token service; a TUI
run's does, only with API credentials.

## The LiveKit implementation

`tddy_coder_cli::LiveKitParticipantHost` implements the port over `tddy_livekit::LiveKitParticipant`:

| Join | `reconnect` | Behaviour |
|---|---|---|
| `Credentials` | true | `run_with_reconnect_metadata`, rejoining on its own |
| `Credentials` | false | mints once, connects once |
| `Token` | false | connects once, publishes metadata from a watcher, ends with the room or on shutdown, logs `READY` |
| `Token` | true | refused: a fixed token cannot be re-minted |

The crate ships a library target (so integration tests can import the host) and the `tddy-coder`
binary. Tests that run the built binary live in its `tests/`, because `CARGO_BIN_EXE_tddy-coder`
exists only for the package that owns the binary.

## Metadata merge helper

`merge_participant_metadata_json` is defined in `tddy-changeset`'s `session_participant_metadata`
module, re-exported by `tddy-core` and by `tddy-livekit`.
