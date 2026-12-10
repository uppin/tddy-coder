# 2026-12-10 — Find openssh and gcr ssh-agent sockets for an OS user
**Type:** Fix

The daemon-host ssh-agent lookup now also tries `$XDG_RUNTIME_DIR/gcr/ssh` (GNOME's gcr agent) and `$XDG_RUNTIME_DIR/openssh_agent` (OpenSSH's own agent) in the per-user runtime directory — the candidate set the target-side probe already used — with the existing socket-kind and permission semantics unchanged. Tests: `finds_the_openssh_agent_socket_in_the_runtime_dir` and `finds_the_gcr_ssh_socket_in_the_runtime_dir` in `packages/tddy-host-service/src/ssh_agent.rs`.
