# 2026-12-18 — Session pointers move to tddy home with per-session PATH wrapper

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `session_pointer.rs`: added `SESSION_TOOLS_BIN_SUBDIR` (`"bin"`), `SESSION_TOOLS_WRAPPER_NAME` (`"tddy-tools"`), `write_session_tools_wrapper{,_on}` (writes the `0755` POSIX wrapper execing the real binary with `--session-file <pointer>`), `render_session_tools_wrapper`, and `prepend_path_entry`. Deleted `SESSION_POINTER_FILE` and `find_session_pointer{,_on}`.
- `turn_files.rs`: `write_session_pointer(pointer_dir, pointer)` writes `<pointer_dir>/session.json` (`0600`, no `info/exclude`); still refuses a pointer held by a live owner of another session; the wrapper is tracked via `track_written` and removed on drop with everything else.
- `backend/spec_headless.rs`: the turn's pointer and wrapper land in the request's session dir (a per-turn temp scratch dir when the request names none), with `<session_dir>/bin` prepended to the child's `PATH`; never in the workdir.
- `agent_env.rs`: `agent_child_env` accumulates a launch `PATH` ahead of the inherited base `PATH` instead of replacing it, so PTY-spawned agents keep the directories their binaries and system tools resolve through.
- `backend/turn_process.rs`: `spawn_turn_command` keeps the turn's `PATH` entries ahead of the executable's directory (which still precedes the daemon's `PATH`), so the turn child's `bin/tddy-tools` wrapper stays resolvable.
- Docs: [architecture.md](../architecture.md), [README.md](../../README.md). Tests: `tests/session_pointer.rs`, `tests/headless_protocol_unit.rs`, `agent_env::agent_env_tests` (`a_launch_path_is_prepended_to_the_inherited_base_path_instead_of_replacing_it`, `a_launch_path_without_an_inherited_path_stands_alone`).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
