# tddy-pty-contract

Contract part of `tddy-pty`: the `PtySpawner` port (spawn and adopt), the values a terminal is
spawned or adopted from and reports, the registry of live PTY masters and the terminal variables.
It opens no terminal. `tddy-pty` implements the port; `tddy-pty-testing` implements it for tests;
`tddy_pty_api` re-exports everything here.
