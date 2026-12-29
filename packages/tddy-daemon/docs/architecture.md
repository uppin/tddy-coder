# tddy-daemon architecture

`tddy-daemon` is wiring only: it loads configuration, assembles every RPC
service from its owning crate, and serves them. See
[daemon-endpoint.md](daemon-endpoint.md) for the endpoint itself. This page
records what the wiring installs into other crates' slots.

## What `runtime::build` installs

`runtime/build_context.rs` (`BuildContext`) is the one install point for
the stdio framings the daemon's process needs, each
`tddy_stdio::framing()` and each `let _ =` (an install already made by an
embedding host is kept):

- `tddy_core::toolcall` — the toolcall listener and client;
- `tddy_session_tool_client` — every tool call over a local socket;
- `tddy_daemon_sandbox` — every jail the daemon talks to over its pipes;
- `tddy_supervisor` — the daemon's calls to the supervisor's privileged
  socket, since `#flat-t4` 12 (PR #1571).

Because both `tddy-daemon`'s `main` and Tddy Desktop's daemon host reach
`runtime::build`, that one line covers both processes; the desktop needs
no install of its own. A crate the daemon merely calls does not get a
framing installed for it: each deep crate that opens channels through free
functions holds its own slot and fails loudly (`NoStdioFraming`) until its
binary or wiring installs one.
