# tddy-agent-launch-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-agent-launch` that need the
host service's or the key loader's implementation, so `tddy-agent-launch` names only their interfaces.

Four clone over a real `sshd`, with the real `ssh-agent`, the `tddy-askpass` helper and the host
service's askpass endpoint (`tests/support/`):

- `agent_git_ssh_acceptance.rs` - an agent's `git` over SSH asks the session's owner.
- `clone_askpass_acceptance.rs` - a start's clone, its key and its refusals.
- `local_own_session_ssh_key.rs` - a local session's own key, settled on the daemon host.
- `real_git_interop.rs` - the same with the real `git`.

Five run the real key loader (the last four over `tests/target_login_support/`):

- `start_key_unlock_acceptance.rs` - a start's key prompt as a step of the start.
- `target_git_key_acceptance.rs` - the git key of a session on a target.
- `target_key_passphrase_acceptance.rs` - a locked key on a target.
- `target_agent_git_ssh_acceptance.rs` - a target session's agent asking mid-session.
- `target_connection_key_acceptance.rs` - the daemon host's key for dialling a target.
