# The session host is given its assembly (`#flat-t4` 39b)

- `DaemonSessionHost::new` takes a `HostAssembly` (sandbox ports, git resolver, stdio framing) in place of the sandbox ports.
- `with_ssh_shells` installs the OpenSSH shells. A host with none refuses a tool call of a session on an ssh host, by name.
- New parts: `contract/` (`HostAssembly`) and `testing/` (`a_host_assembly()`, `AShellOfThisMachine`).
- The crate no longer names `tddy-git-exec`, `tddy-stdio` or `tddy-remote-shell`.
