# 2026-12-27 — Two session-lifecycle tests stop racing the daemon

- `a_tmux_run_agent_whose_client_detached_lists_active_while_the_daemon_watches_it` waited 10 s for the daemon's
  first look at a detached agent, which comes after 10 s. The daemon of this test now looks every 50 ms.
- `a_warp_cli_host_session_records_its_resume_token_through_the_adapter` opened the terminal of a stand-in `warp`
  that exits by itself, and failed when it had already exited. The stand-in now waits until its report was read.
- Tests only.
