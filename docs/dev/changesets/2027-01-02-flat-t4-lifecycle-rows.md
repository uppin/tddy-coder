# 2027-01-02 — the session host is given its exec tools and its demo VM service (#flat-t4 79)

Rows P291 and P313 of the flat-dependency allowlist are gone. `DaemonSessionHost` takes `SessionTools`
(`ExecTools`, `ShellExecTools`, `OfferedTools`, all of `tddy-tool-engine/api`) through `with_session_tools`, and
the `demo_vm.DemoVmService` that `tddy-daemon` builds through `with_demo_vm`. The tool-call log is the library
part `tddy-tool-engine/call-log`, and `SessionToolRole` is in `tddy-tool-engine/api`. A host with no tools refuses
a call outside a jail, by name. The daemon behaves as before.

## Decisions

- One PR for both rows: they change the same files.
- The host is given the demo VM service, not its state, which it only handed back. The slot is an `RpcService`.
- Three small ports in one value, so a host cannot run tools it cannot list and `ExecTools`'s other
  implementations are untouched.
- The call log is a library over the `Fs` it is handed, not a fourth port.
- A worktree path that is not UTF-8 still fails as before: the injected tools get the empty root.
- `with_session_tools` also fills `tddy-daemon-sandbox`'s process-wide slot, as `new` did.
- The lifecycle crate's tests assert the route against a double; what the engine sends is asserted in
  `tddy-tool-engine`.
