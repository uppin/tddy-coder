# 2026-12-19 — A one-call start no longer sends a `PATH` the target cannot expand
**Type:** Fix

For an agent with no hook shim, a one-call target start (#host-launch 5/5) put the literal `<worktree>/.tddy/bin:~/.tddy/bin:$PATH` in the manifest's environment. The shipped launch script exports every manifest value `shlex`-quoted, so `~` and `$PATH` never expanded. The agent's `PATH` lost the login's own directories, and the script itself then failed with `tmux: command not found`. A live start on the Coder workspace remote-big (`tddy-session-driver --launch-script`) found it.

- `launch_manifest::place_agent_path` is now the one place a one-call manifest's `PATH` is set. A hooked launch puts its shim directory before a concrete `PATH`, as before. A launch with no shim sends no `PATH`, and the script builds `<worktree>/.tddy/bin:$HOME/.tddy/bin:<login PATH>` on the target, as it already did.
- `target_agent_path` now only names that order; it is never sent.

Covered by `tests/host_launch_agent_path_acceptance.rs`, which runs the shipped Coder example with a stand-in `tmux`. It failed with exactly the remote-big error before the fix; the hooked case is unchanged. Scoped, on macOS: `cargo test -p tddy-agent-launch --lib` 534/534, the `host_launch_*` one-call suites, `clippy --lib --tests --no-deps -D warnings`. Linux: CI.
