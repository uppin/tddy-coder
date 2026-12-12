# 2026-12-12 — Target sessions run in tmux by default (daemon)

**Type:** Feature (test support)

The target stand-in (`remote_target.rs`) gains what the target-tmux default's acceptance tests
need: `StandInSshTarget::behind_ssh_without_tmux()` — a machine whose login `PATH` holds its agents
directory and its own `bin` only, so an installed agent is found and no system tool (tmux among
them) is, whatever the host runs — and `StandInSshTarget::the_connection_fails(hostname)` — the
stand-in `ssh` still answers the daemon host's `-G` question, then fails every connection as
OpenSSH does (the complaint on stderr, exit 255, the remote command never run).
