# 2026-12-10 — The session host carries the daemon-run git's key gate

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7)

`DaemonSessionHost::with_git_key_gate` installs the gate that settles a remote's SSH key before the
daemon's own git runs (`svc_git_key_gate_wiring.rs`), and `git_key_gate()` reads it back — the port
`tddy-worktree-service` owns, held on the host's installs so the composition root builds it once
and the project and exec-tool handlers read it from there. `None` — a host with no gate installed —
runs that git as before.
