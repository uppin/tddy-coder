# 2026-12-19 — The driver starts through the host launch script and unlocks the git key

**Type:** Feature

The driver used to start a target session only through `launch_on_target`, the many-call path. A
daemon on a host with a cached launch script never takes that path, and the driver had no git-key
step at all. So the live remote-big check could not exercise either of what a real start does there.
This change adds both:

- **`--launch-script`** starts in one call through the target's installed `~/.tddy/bin/tddy-start-session`.
  The manifest comes from `tddy_agent_launch::launch_manifest::plan_target_agent`, which was pulled out
  of `harness_launch::launch_through_the_host_script` unchanged, so a daemon start and the driver
  build it with one function. The manifest carries no `PATH` of the driver's making: the script builds the agent's
  `PATH` on the target (#1267 fixes the same literal default in the daemon). Its expected hash is the installed script's, hashed on the target (the
  driver has no roster). A missing script fails the start and names it. The agent runs in the tmux
  session the script names. The driver attaches its terminal through `TargetTmux`, judges the startup
  window as the other paths do, and `stop_session` ends that tmux session.
- **`--git-url <remote>`** settles the remote's key on the target before the launch, with
  `tddy_ssh_key::settle_git_key` as a start settles its clone's key (`KeySite::Target`, default
  lifetime). A locked key missing from the target's agent becomes a `KEY_UNLOCK` step:
  `session_status` answers `{state: starting, step: KEY_UNLOCK, key}`, the new `wait_for_key_prompt`
  waits for it, and the new `answer_key_prompt {passphrase}` answers it. The passphrase reaches only
  `ssh-add`'s stdin. `--key-prompt-wait-secs` (default 600) bounds an unanswered prompt, and the
  start then fails naming the key.
- `session_status` answers `{state: starting}` while a start runs; it used to wait for the start to
  finish.

The worktree script set is not carried yet:
`docs/dev/todo/2026-12-19-session-driver-worktree-scripts.md`.

Tests: `tests/session_driver_one_call_acceptance.rs` uses a stand-in launch script and `tmux` with a
real `ssh-keygen` key, `ssh-agent` and `ssh-add`. It covers a one-call start driven and stopped, a
missing script, a `KEY_UNLOCK` answered over MCP (key loaded), and an unanswered prompt. The suite's
stand-in `ssh` now hands its stdin on to the command; before, a background job got `/dev/null`.
`key_prompt.rs` has unit tests.
