# 2026-12-22 — Bazel builds the daemon crates

Eleven more crates build and test under Bazel: `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`,
`tddy-telegram`, `tddy-terminal-rpc` (its protobuf build script runs too), `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service` and
`tddy-tool-engine`, with 211 test targets (one of them `tddy-service`'s `unbundle_service_split`, which reads `tddy-terminal-rpc`'s proto and
is back now that the crate is on Bazel). Forty-seven of the sixty-four tests planned out ran unchanged. Seventeen test files stay out, each with a TODO naming what closes it: a
crate still off Bazel (LiveKit, session-lifecycle), a host tool (`rg`, `tmux`, a real `ssh` alias), web-package fixtures, a sibling crate's source read at compile time, or the stub git's missing `upload-pack`. Cargo, nix, `./test` and CI are unchanged.
