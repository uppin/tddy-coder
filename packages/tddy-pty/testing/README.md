# tddy-pty-testing

Library for tests, part of `tddy-pty`: `a_pty_spawner()`, a `PtySpawner` that runs a test's program
on a real pseudo-terminal, for the suites of a crate that may not depend on `NativePtySpawner`. It
adopts no terminal.
