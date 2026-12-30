# The session host builds the conversation drivers itself

`DaemonSessionHost::agent_roster` (`packages/tddy-session-lifecycle/src/connection_service/handler_state.rs`)
constructs `LocalConversationDrivers`, an implementation of `tddy-agent-backend`, through the crate's
`tddy-core` edge (allowlist row `P286`).

Cutting `P286` (`#flat-t4` 80) has to move this construction to the daemon's wiring, beside the
coding-agent launcher it is paired with. An installer on the session host was not added with #1604:
the `tddy-daemon-rpc` test host would have to call it, and it may not name `tddy-agent-backend`.
