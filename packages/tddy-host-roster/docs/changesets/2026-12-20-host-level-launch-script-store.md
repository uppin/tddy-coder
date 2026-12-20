# 2026-12-20 — launch scripts move to a host-level store

**Type:** Bug Fix

- `src/launch_script_store.rs` (new): `LaunchScriptStore` keeps host-scope and worktree launch
  scripts in `<tddy home>/hosts/launch-scripts.yaml` (`LAUNCH_SCRIPTS_FILE`), keyed by roster host
  id (and repository key for worktree scripts). A missing or blank file is empty. A file that cannot be
  read or parsed is `RosterError::Store` naming the path. A put of an unchanged body keeps its
  installed hash.
- `src/roster.rs`: put, get, install and the worktree put and get read and write
  `HostRosterDeps.launch_scripts` under the caller's tddy home (`resolved.base`). The
  host-on-the-caller's-roster check is unchanged.
- `src/model.rs` / `src/store.rs`: `RosterRecord` no longer has `launch_scripts` /
  `worktree_scripts`. Keys an older version left are carried through `extra` and not read (no
  migration: the operator re-runs put + install once per host).
- `roster.rs` 519 → 530 production lines; split deferred by the operator —
  `docs/code-issues/oversized-file-roster.md`.
