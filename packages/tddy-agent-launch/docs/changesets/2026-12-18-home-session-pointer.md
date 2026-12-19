# 2026-12-18 — Session pointers move to tddy home with per-session PATH wrapper

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `cli_session_pointer.rs`: `place_session_pointer` writes `<session_dir>/session.json` plus `<session_dir>/bin/tddy-tools` locally (owner-only, never git-excluded) and `$HOME/.tddy/sessions/<session_id>/session.json` plus wrapper on ssh/remote targets; `session_pointer_path`, `session_tools_bin_dir`, `PointerPlacement`, `PlacedSessionPointer { path, bin_dir, host }`, `target_session_pointer_path`, `remove_pointer_file`, and `removing_session_pointer_on_exit` replace the worktree/`info/exclude` machinery. No pointer is ever written into a worktree.
- `opencode_cli_spawn/{start_steps,resume,harness_launch}.rs`, `launch_manifest.rs`, `slot_files_over_shell.rs`, `split_session_pointers.rs`: starts, resumes, and split spawns place `<session_dir>/session.json` plus the wrapper and prepend `<session_dir>/bin` to the agent's `PATH`; `launch_manifest` honors `executable` file entries and absolute target paths for the pointer and wrapper.
- `svc_signal_delete_session.rs`: exit/delete removal takes the pointer and wrapper from the session dir (locally and on the recorded ssh target), never the worktree.
- `remote_agent_launch.rs`: `target_login_exec` appends the target login's own `PATH` behind a launch `PATH` (`PATH='<bin>':"$PATH"`, expanded on the target), so remote `env -i` spawns keep resolving the agent's bare command.
- Docs: [module-layout.md](../module-layout.md). Tests: `cli_session_pointer/cli_session_pointer_unit_tests.rs`, `split_session_pointers/split_session_pointers_tests.rs`, `tests/host_launch_*_acceptance.rs`, `tests/remote_agent_launch_acceptance.rs`, `tests/slot_files_over_shell_acceptance.rs`, `remote_agent_launch::a_launch_path_is_prepended_to_the_target_login_path_instead_of_replacing_it`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
