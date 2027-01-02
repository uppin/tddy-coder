# The session host is given what serves its terminals (`#flat-t4` 45b)

- `terminal_session_ports` is public; `terminal_session_entry` and `terminal_session_service` are gone.
- `with_terminal_serving` installs the service a session room serves. A host without it refuses a room, by name.
- New parts `whole/terminal-tests` and `whole/cli-agent-tests` hold the suites that drive the real terminal service.
- The crate no longer names the implementation of `tddy-terminal-rpc`.
