# 2026-12-28 — Terminal capture is a library part, and the terminal crates hold the Tasks port

**Type:** Refactor

- `#flat-ports` 15/16. Cut the allowlist rows `P436` (`tddy-cli-sessions`), `P445` (`tddy-coder`),
  `P493` (`tddy-pty`), `P558` (`tddy-terminal-rpc`), `P561` (`tddy-tool-engine`) and `P568`
  (`tddy-vm`), all to `tddy-task`, in production and tests. No row was added.
- `TerminalCapture`, the text grid and `CaptureRecording` moved to the new library part
  `packages/tddy-task/terminal`; the old paths re-export them.
  See [terminal capture](../../../packages/tddy-task/docs/terminal-capture.md).
- The six crates take `Tasks` / `TasksFactory` from their caller, and their tests run on `MemTasks`.
  The cap-eviction suite moved to `packages/tddy-tool-engine/whole/wiring-tests`.
  See [the Tasks port](../../../packages/tddy-task/docs/tasks-port.md).
- `TaskHandle` publishes status with `send_replace`: with no receiver alive, `watch::Sender::send`
  refused the terminal status and a late watcher read `Running` forever.
