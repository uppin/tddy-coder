# 2026-12-23 — `tddy-tools send` on a macOS target answers valid JSON

- The `tddy-tools` shim installed on a target computed its timestamp with `date +%s%3N`, which only GNU `date` understands; on a host whose `date` is not GNU's
  (macOS) it printed `%3N` literally, and `send` answered something that was not JSON, so an agent could not read its own `message_id`. The shim now uses POSIX `date`.
- The `sent_at_unix_ms` in that answer therefore has **whole-second** resolution (it was milliseconds on Linux). Nothing reads it: the report that reaches the
  orchestrator carries the daemon's own millisecond timestamp, taken when the message is received, and messages are matched by `message_id`.
