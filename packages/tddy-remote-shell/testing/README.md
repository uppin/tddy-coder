# tddy-remote-shell-testing

A **library for tests** (part of `tddy-remote-shell`, `testonly`): `InMemoryShell`, the scriptable
double of the remote-shell port, and `contract::assert_behaves_like_a_remote_shell`, the suite
every transport is held to. It depends on the port contract and the redaction library only.
