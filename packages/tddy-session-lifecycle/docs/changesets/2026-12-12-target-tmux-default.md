# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature (acceptance tests)

End-to-end acceptance tests for the target tmux default (`#target-tmux-default` 1/2), through the
real `DaemonSessionHost`: `a_target_start_with_no_tmux_choice_runs_its_agent_in_tmux` (an unset
start on a target runs the agent in the tmux session `tddy-<id>` there, recorded in the session's
metadata), `a_tmux_less_target_refuses_an_unset_target_start_naming_the_opt_out`
(`FAILED_PRECONDITION` naming tmux and `run_in_tmux = false`, nothing created) and
`an_unset_target_start_on_an_unreachable_target_is_unavailable` (`UNAVAILABLE` with the transport's
own reason, nothing created). The default also moved three existing tests' subject, updated with
it: the sandbox and split-placement refusals now expect the conflict refusal on the effective
choice (`run_in_tmux cannot be combined with …`), `the_remote_agents_exit_status_ends_the_terminal`
pins the direct-run contract with an explicit `run_in_tmux: Some(false)`, and the tmux-tabs suite's
listing and startup re-attach tests account for the session's own agent tmux session. The
Coder-workspace stand-in's login shell now handles what a tmux run asks of it — `-c <command>`
inside `$TMUX` (tmux runs a pane's command with its default shell, which is the login's) and no
arguments (a pane's default shell) — and the workspace keeps its tmux socket in its own `tmp/`;
without these the default could not start an agent in tmux on a Coder workspace at all.
