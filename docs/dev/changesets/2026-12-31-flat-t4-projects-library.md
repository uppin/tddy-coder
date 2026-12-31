# 2026-12-31 — The project registry is a library

**Type:** Refactor (#1665, `#flat-t4` n44)

- `tddy-projects` is a library (guide, _Corrections_): the store of `projects.yaml` over the filesystem port it is
  handed, and the rules of a project row. Rows P20, P142, P220 and P298 leave.
- New contract part `tddy-projects/contract`: `ProjectData`, the values it holds, `refuse_if_deleted` and the
  `ProjectStore` port. `tddy-projects:api` re-exports them beside `ProjectHandler`.
- The ref-name rules are in `tddy-git/contract`; `tddy-git:api` re-exports them, so no caller changes.
- `ProjectServiceImpl` and `build_project_entry` are in `tddy-daemon-rpc`; `resolve_remote_git_repo_path` and its
  suite are in `tddy-daemon-kernel/config`.
- The two provisioning functions ask whether a checkout exists through the `Fs` they are handed.
- Lines (production / tests): `tddy-projects` 646 / 1,723; `tddy-projects/contract` 144 / 0; `tddy-git/contract` 573 / 0;
  `tddy-daemon-kernel/config` 1,761 / 1,075; `tddy-daemon-rpc` 27,317 / 22,453 (over the limit before this PR; it gains
  the adapter only it uses).
