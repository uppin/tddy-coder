# tddy-terminal-rpc-interface

Flat-dependency class: `interface` (its tonic adapter names `tddy-service-interface`). The `terminal_session` protocol of `tddy-terminal-rpc`: the messages, the
`TerminalSessionService` trait and server, the tonic adapter, client and server, and the serialized descriptor set.
It owns the build script, which an `:api` cannot have. It depends only on what the generated code names:
`tddy-rpc`, `tddy-service-interface` and `log`.
