# 2026-12-31 — The registry is a library

**Type:** Refactor

- The crate holds `project_storage` and `project_provision` only. The `ProjectService` adapter is in
  `tddy-daemon-rpc`, `resolve_remote_git_repo_path` in `tddy-daemon-kernel/config`, and the values and the
  `ProjectStore` port in `tddy-projects/contract`.
- It no longer depends on `tddy-core`, `tddy-git:api`, `tddy-service-interface` or its own `:api`.
- The provisioning functions ask `Fs::metadata_follow` whether a checkout exists.

Node n44 of `#flat-t4` (#1665).
