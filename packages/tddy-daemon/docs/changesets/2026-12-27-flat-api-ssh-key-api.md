# 2026-12-27 — The daemon builds and re-exports the key gate

**Type:** Refactor

- `SettlingGitKeyGate` moved here from `tddy-daemon-rpc`, into `runtime/mount_host`
  (`settling_git_key_gate.rs`, beside the code that builds it) and re-exported from the crate
  root, with its acceptance suite. It lives here because `tddy-worktree-service`, the port's
  owner, must stay below `tddy-spawn`, whose OS-user shell the gate settles keys over — and this
  crate already depends on both. No wiring change: `mount_host/git_key_gate.rs` builds the same
  gate from the new home.
- The crate's `test_bins` gains `tddy-askpass` (the gate's suite spawns the helper), and the
  acceptance lists (`daemon-rpc.txt`, `flat-api-actions-api.txt`,
  `flat-api-remote-shell-api.txt`, this node's), `askpass_helper_shipping`'s package list and
  the root `e2e-root-files` name `tddy-daemon` for the suite.
- No behaviour change: the suite moved with its `use` path only and kept its assertions.

Node n8 of `#flat-api` (#1463).
