# 2026-12-22 — Bazel builds the coder crates

Eight more crates build and test under Bazel: `tddy-coder`, `tddy-agent-launch`, `tddy-cli-sessions`, `tddy-session-driver` (with its binary), `tddy-session-split`, `tddy-host-roster`, `tddy-demo` and `tddy-demo-vm-service`, with 109 test targets.
35 of the 50 tests planned out ran unchanged. Moving `tddy-coder` and `tddy-agent-launch` also brings back what waited for them: 39 `tddy-integration-tests` files and all of `tddy-spawn`'s tests.
15 test files stay out, each with a TODO naming its cause: the host's `tmux` and `sshd`, a source in a crate that is not on Bazel, and two whose `send` answer is not one JSON line.
The integration tests that shared fixed temp-directory names now use a name of their own per process, so parallel runs no longer collide.
Cargo, nix, `./test` and CI are unchanged.
