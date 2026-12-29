# `StdioEndpoint` — `tddy-rpc` over a framed byte channel

**Module**: [`src/endpoint.rs`](../src/endpoint.rs) · re-exported as
`tddy_stdio::{StdioEndpoint, spawn_child_endpoint, ChildEndpoint}`

A `StdioEndpoint<S>` layers `tddy-rpc`'s `ServerEngine` and `ClientEngine` over one duplex byte
channel carrying length-prefixed frames. It hosts `service` for requests from the peer and returns a
`StdioRpcClient` for calling into the peer, over the same channel, so either side can call the
other. One writer task owns the write half, so a request and a response never interleave
mid-frame.

## Constructors, and the transport each stamps

The endpoint's `ServerEngine` stamps every request it hosts with a `RequestTransport`
([`tddy-rpc` request-transport.md](../../tddy-rpc/docs/request-transport.md)). The endpoint knows
what its channel is in two of its three constructors. In the third it does not, so the caller names
it:

| Constructor | Channel | Transport stamped |
|---|---|---|
| `from_process_stdio(service)` | this process's own stdin/stdout, to the peer that spawned it | `Pipe` |
| `spawn_child_endpoint(..)` (through `from_child_stdio`) | a child this crate spawns with `tokio::process::Command` | `Pipe` |
| `from_duplex(reader, writer, service, transport)` | any already-open `AsyncRead` / `AsyncWrite` pair the caller owns | **`transport`, as the caller names it** |

`from_duplex` wraps a channel somebody else opened: a Unix socket an accept loop handed over, or a
jailed child's stdio that platform-specific spawn code (Seatbelt `sandbox-exec`, Linux namespaces)
converted into async handles. The endpoint cannot tell a socket from a pipe, so **whoever opened
the channel names it**, and every request hosted over it carries that transport. A frame's own
bytes cannot change it.

In practice a Unix-socket opener passes `RequestTransport::UnixSocket` — the agent tool socket, the
sandbox tool socket, the toolcall listener and its client, the supervisor socket, the host-session
socket — and a jail's piped stdio passes `RequestTransport::Pipe`. The full list is the stamping
table in [request-transport.md](../../tddy-rpc/docs/request-transport.md#where-each-transport-is-stamped).

## The `StdioFraming` port

A library that speaks RPC over a socket or a pipe pair takes the port of
[`tddy-stdio-contract`](../contract/README.md) instead of building a `StdioEndpoint`.
`StdioFraming::open(reader, writer, service, transport)` returns the client for the peer, the loop
the caller has to run, and a signal that fires once that loop has started. `tddy_stdio::framing()`
(`src/framing.rs`) implements the port over `StdioEndpoint::from_duplex`;
`tddy_stdio_testing::framing()` implements it for tests over the codec and engines of `tddy-rpc`.

The wiring side chooses the implementation, in one of two ways:

- **A value in the constructor.** `AgentToolSockets::new(placement, framing)` and
  `HostSessionSockets::new(framing, fs)`.
- **Installed once per process.** Code reached through free functions reads a framing installed by
  `install_stdio_framing`; without one the call fails with `NoStdioFraming`. A second install is
  refused with `StdioFramingAlreadyInstalled` and keeps the first. Each of these has its own slot:

| Slot | Read by |
|---|---|
| `tddy_toolcall::toolcall` (re-exported as `tddy_core::toolcall`) | the toolcall listener and `dispatch_toolcall`, `tddy-cli-sessions`' per-session workflow listener, `tddy-coder`'s `--stdio` remote control and host-session client |
| `tddy_session_tool_client` | `connect_sandbox_ipc`, and so every tool call over a local socket |
| `tddy_daemon_sandbox` | `bridge_sandbox_stdio`, and so every jail the daemon talks to over its pipes |
| `tddy_sandbox_runner` | the tool IPC server and the `--stdio` service (since `#flat-t4` 12, PR #1571) |
| `tddy_supervisor` | the privileged socket's server and `SupervisorClient` (since `#flat-t4` 12) |

| Process | Installs |
|---|---|
| `tddy-coder`, `tddy-demo` | toolcall |
| `tddy-tools` | toolcall, tool client |
| `tddy-daemon` and Tddy Desktop (`tddy_daemon::runtime::build`) | all three, plus supervisor |
| `tddy-sandbox-runner` (`whole`) | sandbox runner |
| `tddy-supervisor` (`whole`) | supervisor |
| a `DaemonSessionHost` built with the default builders | toolcall, sandbox bridge |

No other binary of the workspace reaches a reader of an installed framing.

## Tests

`tests/test_framing_interop.rs` holds `tddy_stdio::framing()` and `tddy_stdio_testing::framing()` to
the same wire. `tests/stamps_the_transport_its_opener_names.rs`: a request over `from_duplex` is stamped with the
transport the channel was opened as, and a frame claiming the in-process bridge is stamped with the
channel's transport instead.

## Related

- [Multi-transport RPC (product)](../../../docs/ft/coder/rpc-multi-transport.md)
- [`tddy-toolcall` architecture](../../tddy-toolcall/docs/architecture.md) — the toolcall listener and client, both over the installed framing
- [changesets/](./changesets/)
