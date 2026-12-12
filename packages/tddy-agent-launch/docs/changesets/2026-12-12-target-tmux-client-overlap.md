# 2026-12-12 — A new client never races a dropped one into a target's tmux

**Type:** Bug Fix

`target_tmux_tab.rs`'s `wait_for_dropped_clients_fragment(name, polls)` polls
`tmux list-clients -t =<name>` on the target every 0.1 s while it lists a client, for at most
`polls` pauses; at the bound it warns on stderr (`tddy: a client is still attached to tmux session
<name>; attaching anyway`) and the attach goes on. The three commands that attach to tddy's own
target tmux sessions run it first — `target_tmux_attach_command` (the re-attach after a dropped
connection, the daemon-start re-attach), `remote_agent_tmux_command` (the main agent's start and
Resume) and `target_agent_tmux_tab_command` (an agent tab's start and Resume) — bounded at
`DROPPED_CLIENT_WAIT_POLLS` = 100 polls of `DROPPED_CLIENT_POLL_SECONDS` = 0.1 s (10 s). On tmux
3.6a a client killed while another connects can end the tmux server, and every agent in it with
it; a session that does not live, or a target with no tmux server, lists nothing and the wait ends
at once. A tab on a person's own tmux session (`target_tmux_tab_command`) never waits.

The recording-tmux test harness answers `list-clients` (a client for the first
`FAKE_ATTACHED_POLLS` calls) and gained a stand-in `sleep`, so the bounded wait costs no time; its
stubs are now written through `tddy_testing_commons`' `write_executable_script`, which never holds
a write fd in the test process — a sibling test's fork had carried one into a non-exec'ing child,
and the stub's exec answered `ETXTBSY` (seen once in twenty parallel module runs). The re-attach
acceptance test dropped its test-side settle: the product does the waiting.

Closes the backlog entry *A killed target tmux client overlap can end the server* (2026-12-12).
