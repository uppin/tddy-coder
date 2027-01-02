# The session manager is given what opens its terminals (#flat-t4 46b)

`CliSessionManager` spawns and adopts PTYs through the `PtySpawner` port and no longer depends on
`tddy-pty`'s implementation (allowlist row P434). The session host installs the spawner its
`HostAssembly` carries; `with_pty_spawner` serves a manager no host is built over. With none, a spawn
is refused by name. `PtyRuntime::spawn` had no caller and is gone. The daemon behaves as before.

Four suites that assert the real pump's ordering moved to `whole/wiring-tests`, with a new one for a
terminal the supervisor hands over.
