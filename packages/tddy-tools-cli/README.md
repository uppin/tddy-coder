# tddy-tools-cli

Builds the **`tddy-tools`** binary: the agent's tool and MCP binary (`--mcp`, `submit`, `ask`,
`pty-relay`, `session-hook`, `notify`, `restructure`, …). The binary keeps its name and path
(`target/{debug,release}/tddy-tools`); only the package that builds it is called `-cli`, so agents,
the daemon, the sandbox and every script that resolves the binary by name are unaffected.

This package is the wiring crate. `src/main.rs` parses the command line (including global
`--socket` and `--session-file` flags resolved via
`tddy_tools::session_source::resolve_current_session_with_file`), installs
`tddy_livekit::room_connector::LiveKitRoomConnector` once into
`tddy_tools::session_tool_client::install_room_connector`, hands the same connector to
`tddy_terminal_rpc::pty_relay::run_pty_relay` (with `tddy_tools`' parsed arguments and the
`tddy_pty::NativePtySpawner` it names), and dispatches every subcommand into the library's command
modules (`cli`, `index_client`, `notify_cli`, `pty_relay`, `remote_cli`, `session_hook`) or to the crate that owns
it (`tddy_bsp`, `tddy_code_analysis`, `tddy_code_restructuring`). It binds LiveKit unconditionally:
there is no `livekit` feature and no build without a room transport. Everything else lives in
[`tddy-tools`](../tddy-tools/README.md), which names no LiveKit crate.

```bash
scripts/bazel-bins.sh --profile debug --bin tddy-tools --out target/debug   # stage target/debug/tddy-tools
./test -p tddy-tools-cli                                                    # the suites that run the built binary
```

The suites in `tests/` drive the binary from outside (`assert_cmd`, the real `--mcp` stdio wire).
They live here because `cargo_bin_cmd!` / `CARGO_BIN_EXE_tddy-tools` resolve only in the package that
builds the binary; suites in other packages find it through `workspace_bin`, which under `./test` is the
copy Bazel builds for a target that lists it in `test_bins`.

Every startup refusal (unreadable session pointer, CLI parse error, missing subcommand, runtime or
`run()` failure) goes through `report_startup_refusal` in `src/main.rs`: the exact reason is logged
with `log::error!(target: "tddy_tools::startup")` when `TDDY_TOOLS_LOG_FILE` is active, and printed
once to stderr in all cases. Exit codes stay unchanged (`1` for pointer/runtime failures, `2` for
usage errors, `0` for `--help` / `--version`, which log nothing).

The rule that keeps LiveKit out of the library:
[satellite ratchet](../tddy-daemon-extensions/docs/extension-ports.md#the-satellite-rule-and-its-ratchet).
