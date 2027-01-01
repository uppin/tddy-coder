# 2026-12-31 — The session host is given its session files

**Type:** Refactor (#1664, `#flat-t4` n64b)

- The host asks an installed `HostSessionFilesSource` (`with_session_files`) for its session files, and no longer
  depends on `tddy-session-files`' implementation. `with_artifact_manifests` is gone, and `split_sessions()` is public.
- A host with no session files answers `FAILED_PRECONDITION` ("no session files are installed on this host").
  `test_util::NoContextDocuments` is the double for suites that list sessions.
