# 2026-12-27 — The LiveKit terminal suites drive `tddy-coder` from a room

**Type:** Refactor

`#e2e-rigs 5/6` ([#1495](https://github.com/uppin/tddy-coder/pull/1495)), on the terminal rig of
[#1470](https://github.com/uppin/tddy-coder/pull/1470).

- **Before**, two suites of `tddy-livekit-compat-tests` served the terminal from a LiveKit participant inside the test and
  linked 93 crates of this repository. **Now** one suite, `livekit_terminal_rpc` in `packages/tddy-e2e/livekit`, starts
  `tddy-coder` in daemon mode, lets it join a room, and is another participant of that room. It links 3 crates of this
  repository: the driver, the wire types and the screen reader.
- **`tddy-e2e-livekit`** (`packages/tddy-e2e/livekit`, class `e2e_rig`): a room of its own on the test server, and an RPC
  client over the room's data channel, written against the LiveKit SDK and the wire types. `tddy-livekit` is part of the
  program under test, so the rig does not link it.
- **Merged, not moved one to one.** The six old tests are three: keys lead the workflow from the feature to its tests, a
  long text typed key by key is echoed whole, and every participant has a terminal of its own on the same workflow.
- **When the program ends early**, or is not ready in time, a suite fails with what the program wrote to stderr
  (`CoderProcess::runs_until`), also while a participant waits for it in the room.
- **The crate `tddy-e2e` is gone.** Only its in-process presenters were left. The packages below `packages/tddy-e2e` and
  its change history stay. The `rpc_demo` example is `tddy-livekit-compat-tests/examples/rpc_demo.rs`.
- **LiveKit targets.** 36 suites join a server, one fewer than before.
- **Measured.** The rebuild times of the
  [terminal suites](2026-12-27-terminal-suites-on-the-coder-rig.md) were not measured again for this suite.
- **Code issues.** The record of `assert_segmented_echo` (116 lines, 6 parameters, when it was deleted) is closed: the
  old LiveKit suite was the last caller of the segmented-echo helpers, about 260 lines, and they are removed.
  `event_to_bytes` is unchanged and its record stays.
- **Backlog.** "Rename the Rust `*_ghostty_virtual_terminal_e2e` tests" (2026-11-08) is resolved: both tests it names are
  gone.
- **Found by these suites, fixed in [#1467](https://github.com/uppin/tddy-coder/pull/1467)**: a panic at the start of the
  program.
