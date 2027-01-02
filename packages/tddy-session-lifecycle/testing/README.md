# tddy-session-lifecycle-testing

Library for tests of a session host: `a_host_assembly()` (the sandbox fixture, the stub git and the
test framing), and `AShellOfThisMachine`, a `RemoteShell` that runs its commands with this machine's
`/bin/sh`, for a suite that stands this host in for a session's target.
