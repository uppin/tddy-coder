# 2026-12-22 — Harden RemoteShell exec tools and split remote_tools submodule

- Split `execute_tool_on_remote_shell` and `remote_tool_*` helpers out of `src/shell.rs` into
  `src/shell/remote_tools.rs` (`shell.rs` reduced from 509 to 300 production lines).
- `RemoteShell::read_to_string`, `RemoteShell::write_string`, and `remote_tool_delete` now check
  command exit status and report stderr failures instead of succeeding silently.
- `remote_tool_read` now applies `read_window::line_window` for `offset`/`limit` paging parity with
  local `Read`.
- `remote_tool_str_replace` now enforces uniqueness (`count > 1` rejected) and reports
  `matchedOccurrences` and `bytes_written`.
- `exec_output_to_process_output` maps negative exit statuses to a non-zero exit status instead of
  saturating to 0.
- Added 6 regression tests in `tests/remote_shell_exec_acceptance.rs`.
