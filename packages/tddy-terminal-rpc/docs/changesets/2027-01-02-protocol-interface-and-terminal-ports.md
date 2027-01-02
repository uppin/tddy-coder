# The protocol is an interface crate, and the host ports are in the interface (`#flat-t4` 45b)

- New crate `tddy-terminal-rpc-interface`: the generated messages, server, client and descriptor of `terminal_session.proto`. `tddy_terminal_rpc::proto` is gone.
- `api/` declares the host ports, their values, `DEFAULT_INITIAL_FRAME_BYTES` and `TerminalServing`; `ServedTerminals` implements it.
- `TerminalKind::from_request` and `from_wrapped_request` are the functions `requested_kind` and `requested_wrapped_kind`.
