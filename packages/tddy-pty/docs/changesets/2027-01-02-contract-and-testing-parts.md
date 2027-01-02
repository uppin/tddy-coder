# A contract for the PTY port, and a spawner for tests (#flat-t4 46b)

The values and the `PtySpawner` port moved from `api/` to `contract/`, which `api/` re-exports, so no
caller changes a path. The port gained `adopt_with_exit_hook`, with no default body. `testing/` runs a
test's program on a real pseudo-terminal.
