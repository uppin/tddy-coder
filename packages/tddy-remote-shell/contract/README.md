# tddy-remote-shell-contract

A **contract** (part of `tddy-remote-shell`): the remote-shell port — the `RemoteShell` trait and
the values its signature names (`ExecRequest`, `ExecOutput`, `StreamedExec`, `InteractiveCommand`,
`FileMode`, `ShellAddress`, `AgentForwarding`, `ExecObserver`, `RemoteShellError`), plus the
recorded-call values and the `RemoteCallSink` that hears of a call. No transport lives here; the
transports are `tddy-remote-shell` itself, and the in-memory shell of its `testing` part
implements this trait.
