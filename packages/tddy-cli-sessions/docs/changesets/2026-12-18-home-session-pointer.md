# 2026-12-18 — Pane PATH merges the launch prefix instead of replacing the default

**Type:** Bug Fix

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `tmux.rs::pane_environment`: a launch `env` carrying `PATH` (the session `bin` directory a session-pointer launch prepends) is concatenated ahead of the pane default `PATH` instead of replacing it. Without the merge, tmux panes lost the user's configured `PATH`, the agent binary it resolves through it was not found, and every tmux launch timed out.
- Docs: [module-layout.md](../module-layout.md). Tests: `tmux::tests::a_launch_path_is_prepended_to_the_pane_default_instead_of_replacing_it`, `tmux::tests::a_pane_without_a_launch_path_keeps_the_pane_default`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
