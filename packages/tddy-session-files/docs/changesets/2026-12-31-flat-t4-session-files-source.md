# 2026-12-31 — The session host is given its session files

**Type:** Refactor (#1664, `#flat-t4` n64b)

- The host is handed its session files: `api/host_session_files.rs` declares `HostSessionFilesSource` and
  `LaunchFilesHost`, `api/service.rs` holds `SessionFilesPorts`, its two companions and `LocalSessionFiles`, and
  `host_session_files::SessionFilesOnHost` implements the port.
- `context_globs`, `SessionContextAgent`, `default_staging_base_dir` and `attachment_prompt` left for their users.
- `whole/wiring-tests` gains the suites that drive these files through a daemon host.
