# tddy-session-lifecycle-contract

Contract: `HostAssembly`, the one value a program hands `DaemonSessionHost::new` for the effects it
chooses once (the sandbox's host effects, the git to run, the framing of its sockets and pipes, what opens its terminals). It
is a crate of its own so that the fixture in `tddy-session-lifecycle-testing`, a library for tests,
can build it.
