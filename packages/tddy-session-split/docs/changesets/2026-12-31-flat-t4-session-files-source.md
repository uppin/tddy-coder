# 2026-12-31 — The session host is given its session files

**Type:** Refactor (#1664, `#flat-t4` n64b)

- `attached_initial_prompt` owns the attachment and changeset prompt lines and takes no session files.
- The session-files service alias is `tddy-session-files/api`'s `LocalSessionFiles`.
