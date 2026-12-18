# Log tddy-tools Startup Refusal Reasons to TDDY_TOOLS_LOG_FILE - PRD

**Date**: 2026-12-15
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Managed Codebase Subagents](../../coder/managed-codebase-subagents.md) - `TDDY_TOOLS_LOG_FILE` (`tddy-tools.mcp.log`) records every startup refusal reason before `tddy-tools` exits
- **Related Feature 1**: [Sandboxed Codebase Mode](../../coder/sandboxed-codebase-mode.md) - In-jail and host MCP server startup failures are diagnosable from `tddy-tools.mcp.log`

## Summary

Route every startup refusal in `tddy-tools-cli` (unreadable/stale session pointer, CLI argument parse error, `run()` / `run_mcp_server()` startup errors such as invalid `TDDY_SUBAGENTS_JSON` or `TDDY_ROSTER_JSON`, and missing subcommand) through a dedicated startup-refusal helper that writes the exact reason to `TDDY_TOOLS_LOG_FILE` via `log::error!` while keeping stderr output clear and non-duplicated.

## Background

During the 2026-12-12 Desktop relaunch incident, `tddy-tools --mcp` exited 1 with `eprintln!("tddy-tools: {unreadable}")` before the MCP handshake. Claude Code showed only `Connection closed`, and `tddy-tools.mcp.log` (`TDDY_TOOLS_LOG_FILE`) contained no entry at all because the error bypassed `log::error!`. Likewise, errors returned from `run_mcp_server()` (e.g. corrupt `TDDY_SUBAGENTS_JSON`) or `Args::parse()` exited without logging to `TDDY_TOOLS_LOG_FILE`.

## Proposed Changes

### What's Changing
- Add a dedicated startup-refusal reporting helper in `tddy-tools-cli` (with `init_logging()` returning whether `TDDY_TOOLS_LOG_FILE` is active):
  - Always ensures stderr receives the human-readable refusal message once (no duplicate line when `TDDY_TOOLS_LOG_FILE` is unset and `env_logger` targets stderr).
  - Always logs `log::error!(target: "tddy_tools::startup", "{message}")` when `TDDY_TOOLS_LOG_FILE` is active so the log file persists the exact refusal before `std::process::exit(code)`.
- Route all startup refusal paths in `main()` through the helper:
  1. `Args::try_parse()` error (`err.use_stderr()`; `--help` / `--version` still exit 0 cleanly without logging an error).
  2. `resolve_current_session` returning `Err(unreadable)`.
  3. Tokio runtime build or `run(args)` (including `run_mcp_server()` seed/roster parse errors) returning `Err(err)`.
  4. Missing subcommand (`None`, exit 2).

### What's Staying the Same
- Exit codes remain unchanged (`1` for unreadable pointer / runtime errors, `2` for clap usage error / missing subcommand, `0` for `--help` / `--version`).
- `TDDY_TOOLS_LOG_FILE` remains append-mode via `tddy_fs::DiskFs::append`; failure to open it still falls back to stderr without panicking.

## Impact Analysis

### Technical Impact
- `tddy-tools-cli`: refactor `init_logging()` and `main()` startup error exits in `src/main.rs` to use a helper; add binary acceptance suite `tests/startup_refusal_logging.rs`.

### User Impact
- Operators and agents inspecting `tddy-tools.mcp.log` immediately see why `tddy-tools` refused to start instead of a silent log paired with `Connection closed`.

## Implementation Plan

1. Add the startup-refusal helper in `packages/tddy-tools-cli/src/main.rs` (unit-testable via `LogTarget` / `report_startup_refusal`).
2. Route `Args::try_parse()`, unreadable session pointer, `run(args)` errors, and missing-subcommand exit through the helper.
3. Verify with binary acceptance tests in `packages/tddy-tools-cli/tests/startup_refusal_logging.rs`.

## Acceptance Criteria

- [ ] When `TDDY_TOOLS_LOG_FILE` is set and `tddy-tools` refuses to start due to an unreadable or dead-owner session pointer, the log file contains the exact refusal reason and the process exits 1
- [ ] When `TDDY_TOOLS_LOG_FILE` is set and `tddy-tools --mcp` fails startup (e.g. malformed `TDDY_SUBAGENTS_JSON`), the log file contains the exact failure reason and the process exits 1
- [ ] When `TDDY_TOOLS_LOG_FILE` is set and `tddy-tools` is invoked with invalid CLI arguments or no subcommand, the log file records the refusal and exits 2 (`--help` exits 0 without logging an error)
- [ ] When `TDDY_TOOLS_LOG_FILE` is unset, stderr receives the refusal message without duplicate lines

## References

### Affected Features (Complete List)
- [Managed Codebase Subagents](../../coder/managed-codebase-subagents.md)
- [Sandboxed Codebase Mode](../../coder/sandboxed-codebase-mode.md)

### Related Documentation
- [tddy-tools-cli README](../../../../packages/tddy-tools-cli/README.md)
