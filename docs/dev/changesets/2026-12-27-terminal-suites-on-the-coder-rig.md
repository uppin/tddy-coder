# 2026-12-27 — The terminal suites read the terminal `tddy-coder` serves

**Type:** Refactor

`#e2e-rigs 4/6` ([#1470](https://github.com/uppin/tddy-coder/pull/1470)), on the rig of
[#1450](https://github.com/uppin/tddy-coder/pull/1450).

- **Before**, seven suites of `packages/tddy-e2e` served `TerminalServiceVirtualTui` from a thread of the test and so
  linked the whole program. **Now** four suites of `packages/tddy-e2e/coder` start `tddy-coder` and are clients of its
  terminal: `grpc_terminal_rpc`, `grpc_terminal_clients`, `grpc_terminal_snapshot`, and `own_terminal`, which starts it in
  a pseudo-terminal. They link the driver, the wire types and the screen reader.
- **`tddy-e2e-screen`** (`packages/tddy-e2e/screen`, class `e2e_rig`): the screen parser and the input encoding of
  `tddy-tui-testkit`, which re-exports both.
- **Merged, not moved one to one.** The old suites repeated each other. What they asserted is asserted in the new ones,
  with these exceptions: that a client which closes its input at once still gets the first screen; that a reconnect
  brings at least 500 bytes (now: that its first frame alone draws the screen); and that `tddy-demo` starts, in a
  test that was `#[ignore]`d and waited for a question the program no longer asks.
- **In-process by design**: the long text typed into the virtual terminal with no RPC between is
  `tddy-tui-testkit/tests/large_echo_direct.rs`, which CI runs.
- **Dependency guard.** The tests of a wiring node may use a rig, not its wire protocol; a wiring node that ships may use
  neither ([flat-dependencies](../guides/flat-dependencies.md#the-classes)).
- **Third-party.** `termwright` and 33 crates only it needed are gone, with the Bazel annotations of `freetype-sys` and
  `yeslogic-fontconfig-sys` and the patch of the latter.
- **Measured** on one machine under load, two runs each. Test programs: 265 MB before, 56 MB after. Rebuild after an edit
  in one test: 9.6 s and 7.5 s before, 2.5 s and 3.0 s after. Rebuild after a change in `tddy-core`: 67 s and 65 s
  before, 109 s and 70 s after. A change in production code does not rebuild faster: Bazel builds the program the
  suites start first, and that sets the time.
- **Code issues.** `event_to_bytes` (49 lines, nesting 5) and `assert_segmented_echo` (116 lines, 6 parameters) moved with
  their files, unchanged; their records are in `packages/tddy-e2e/docs/code-issues/`.
- **Found by these suites, fixed in [#1454](https://github.com/uppin/tddy-coder/pull/1454)**: a full repaint left the
  screen blank where the process has no terminal.
