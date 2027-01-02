# tddy-agent-launch-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-agent-launch` that need the
host service's implementation, so `tddy-agent-launch` names only its interface.

All four clone over a real `sshd`, with the real `ssh-agent`, the `tddy-askpass` helper and the host
service's askpass endpoint (`tests/support/`):

- `agent_git_ssh_acceptance.rs` - an agent's `git` over SSH asks the session's owner.
- `clone_askpass_acceptance.rs` - a start's clone, its key and its refusals.
- `local_own_session_ssh_key.rs` - a local session's own key, settled on the daemon host.
- `real_git_interop.rs` - the same with the real `git`.
